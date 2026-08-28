#define WIN32_LEAN_AND_MEAN
#define WINRT_LEAN_AND_MEAN
#define NOMINMAX

#include "windows_virtual_midi.h"

#include <algorithm>
#include <condition_variable>
#include <cstring>
#include <deque>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Microsoft.Windows.Devices.Midi2.h>
#include <winrt/Microsoft.Windows.Devices.Midi2.Endpoints.Virtual.h>
#include "winmidi/init/Microsoft.Windows.Devices.Midi2.Initialization.hpp"

namespace midi = winrt::Microsoft::Windows::Devices::Midi2;
namespace virtual_midi = winrt::Microsoft::Windows::Devices::Midi2::Endpoints::Virtual;
namespace midi_init = Microsoft::Windows::Devices::Midi2::Initialization;

namespace {

constexpr std::size_t kQueueCapacity = 4096;

void copy_text(const std::string& source, char* destination, std::size_t capacity) {
    if (destination == nullptr || capacity == 0) {
        return;
    }
    const auto length = std::min(source.size(), capacity - 1);
    std::memcpy(destination, source.data(), length);
    destination[length] = '\0';
}

std::uint32_t midi1_ump_word(const std::uint8_t* message, std::size_t length, int& result) {
    if (message == nullptr || length == 0) {
        result = LIMINAL_VIRTUAL_MIDI_INVALID_MESSAGE;
        return 0;
    }

    const auto status = message[0];
    if (status >= 0x80 && status <= 0xEF) {
        const auto expected = ((status & 0xF0) == 0xC0 || (status & 0xF0) == 0xD0) ? 2u : 3u;
        if (length != expected) {
            result = LIMINAL_VIRTUAL_MIDI_INVALID_MESSAGE;
            return 0;
        }
        result = LIMINAL_VIRTUAL_MIDI_OK;
        return 0x20000000u | (static_cast<std::uint32_t>(status) << 16u)
            | (static_cast<std::uint32_t>(message[1]) << 8u)
            | (length == 3 ? static_cast<std::uint32_t>(message[2]) : 0u);
    }

    if (status >= 0xF1) {
        std::size_t expected = 1;
        if (status == 0xF1 || status == 0xF3) {
            expected = 2;
        } else if (status == 0xF2) {
            expected = 3;
        }
        if (length != expected) {
            result = LIMINAL_VIRTUAL_MIDI_INVALID_MESSAGE;
            return 0;
        }
        result = LIMINAL_VIRTUAL_MIDI_OK;
        return 0x10000000u | (static_cast<std::uint32_t>(status) << 16u)
            | (length >= 2 ? static_cast<std::uint32_t>(message[1]) << 8u : 0u)
            | (length == 3 ? static_cast<std::uint32_t>(message[2]) : 0u);
    }

    result = LIMINAL_VIRTUAL_MIDI_INVALID_MESSAGE;
    return 0;
}

struct VirtualMidiPort {
    std::mutex mutex;
    std::condition_variable changed;
    std::deque<std::uint32_t> queue;
    std::thread worker;
    bool initialized{false};
    bool shutdown{false};
    int state{LIMINAL_VIRTUAL_MIDI_CREATION_FAILED};
    std::string error;
    std::string client_endpoint_id;

    VirtualMidiPort() : worker([this] { run(); }) {}

    ~VirtualMidiPort() {
        {
            std::lock_guard lock(mutex);
            shutdown = true;
            queue.clear();
        }
        changed.notify_all();
        if (worker.joinable()) {
            worker.join();
        }
    }

    void finish_initialization(int result, std::string message = {}) {
        {
            std::lock_guard lock(mutex);
            state = result;
            error = std::move(message);
            initialized = true;
        }
        changed.notify_all();
    }

    void run() noexcept {
        try {
            winrt::init_apartment(winrt::apartment_type::multi_threaded);
            auto initializer = std::make_shared<midi_init::MidiDesktopAppSdkInitializer>();
            if (!initializer->InitializeSdkRuntime()) {
                finish_initialization(
                    LIMINAL_VIRTUAL_MIDI_RUNTIME_MISSING,
                    "Windows MIDI Services App SDK Runtime is not installed");
                winrt::uninit_apartment();
                return;
            }
            if (!initializer->EnsureServiceAvailable()) {
                finish_initialization(
                    LIMINAL_VIRTUAL_MIDI_SERVICE_UNAVAILABLE,
                    "Windows MIDI Services could not be started");
                initializer->ShutdownSdkRuntime();
                winrt::uninit_apartment();
                return;
            }
            if (!virtual_midi::MidiVirtualDeviceManager::IsTransportAvailable()) {
                finish_initialization(
                    LIMINAL_VIRTUAL_MIDI_TRANSPORT_UNAVAILABLE,
                    "The Windows MIDI Services virtual-device transport is unavailable");
                initializer->ShutdownSdkRuntime();
                winrt::uninit_apartment();
                return;
            }

            midi::MidiDeclaredEndpointInfo endpoint_info;
            endpoint_info.HasStaticFunctionBlocks = true;
            endpoint_info.Name = L"LIMINAL";
            endpoint_info.ProductInstanceId = L"audio.liminal.sequencer";
            endpoint_info.SupportsMidi10Protocol = true;
            endpoint_info.SupportsMidi20Protocol = false;
            endpoint_info.SupportsReceivingJitterReductionTimestamps = false;
            endpoint_info.SupportsSendingJitterReductionTimestamps = false;
            endpoint_info.SpecificationVersionMajor = 1;
            endpoint_info.SpecificationVersionMinor = 1;

            virtual_midi::MidiVirtualDeviceCreationConfig creation_config(
                L"LIMINAL",
                L"LIMINAL evolving MIDI sequencer",
                L"LIMINAL",
                endpoint_info);
            creation_config.CreateOnlyUmpEndpoints(false);

            midi::MidiFunctionBlock output_block;
            output_block.Number(0);
            output_block.IsActive(true);
            output_block.Name(L"To Live");
            output_block.FirstGroup(midi::MidiGroup(static_cast<std::uint8_t>(0)));
            output_block.GroupCount(1);
            output_block.Direction(midi::MidiFunctionBlockDirection::BlockOutput);
            creation_config.FunctionBlocks().Append(output_block);

            auto virtual_device = virtual_midi::MidiVirtualDeviceManager::CreateVirtualDevice(creation_config);
            if (virtual_device == nullptr) {
                finish_initialization(
                    LIMINAL_VIRTUAL_MIDI_CREATION_FAILED,
                    "Windows MIDI Services rejected the LIMINAL virtual endpoint");
                initializer->ShutdownSdkRuntime();
                winrt::uninit_apartment();
                return;
            }

            auto session = midi::MidiSession::Create(L"LIMINAL virtual MIDI session");
            if (session == nullptr) {
                finish_initialization(
                    LIMINAL_VIRTUAL_MIDI_CONNECTION_FAILED,
                    "Windows MIDI Services could not create the LIMINAL session");
                initializer->ShutdownSdkRuntime();
                winrt::uninit_apartment();
                return;
            }
            auto connection = session.CreateEndpointConnection(virtual_device.DeviceEndpointDeviceId());
            if (connection == nullptr) {
                finish_initialization(
                    LIMINAL_VIRTUAL_MIDI_CONNECTION_FAILED,
                    "Windows MIDI Services could not connect the LIMINAL device endpoint");
                session.Close();
                initializer->ShutdownSdkRuntime();
                winrt::uninit_apartment();
                return;
            }
            connection.AddMessageProcessingPlugin(virtual_device);
            if (!connection.Open()) {
                finish_initialization(
                    LIMINAL_VIRTUAL_MIDI_CONNECTION_FAILED,
                    "Windows MIDI Services could not open the LIMINAL device endpoint");
                session.Close();
                initializer->ShutdownSdkRuntime();
                winrt::uninit_apartment();
                return;
            }

            const auto client_id = virtual_midi::MidiVirtualDeviceManager::GetAssociatedClientEndpointDeviceId(
                virtual_device.AssociationId());
            {
                std::lock_guard lock(mutex);
                client_endpoint_id = winrt::to_string(client_id);
            }
            finish_initialization(LIMINAL_VIRTUAL_MIDI_OK);

            std::vector<std::uint32_t> batch;
            batch.reserve(256);
            while (true) {
                {
                    std::unique_lock lock(mutex);
                    changed.wait(lock, [this] { return shutdown || !queue.empty(); });
                    if (shutdown && queue.empty()) {
                        break;
                    }
                    const auto count = std::min<std::size_t>(queue.size(), 256);
                    batch.clear();
                    for (std::size_t index = 0; index < count; ++index) {
                        batch.push_back(queue.front());
                        queue.pop_front();
                    }
                }

                const auto result = connection.SendMultipleMessagesWordArray(
                    midi::MidiClock::TimestampConstantSendImmediately(),
                    0,
                    static_cast<std::uint32_t>(batch.size()),
                    batch);
                if (midi::MidiEndpointConnection::SendMessageFailed(result)) {
                    std::lock_guard lock(mutex);
                    state = LIMINAL_VIRTUAL_MIDI_SEND_FAILED;
                    error = "Windows MIDI Services rejected a virtual MIDI batch";
                    queue.clear();
                }
            }

            session.DisconnectEndpointConnection(connection.ConnectionId());
            session.Close();
            initializer->ShutdownSdkRuntime();
            winrt::uninit_apartment();
        } catch (const winrt::hresult_error& exception) {
            finish_initialization(
                LIMINAL_VIRTUAL_MIDI_CREATION_FAILED,
                winrt::to_string(exception.message()));
        } catch (const std::exception& exception) {
            finish_initialization(LIMINAL_VIRTUAL_MIDI_CREATION_FAILED, exception.what());
        } catch (...) {
            finish_initialization(
                LIMINAL_VIRTUAL_MIDI_CREATION_FAILED,
                "Unknown Windows MIDI Services failure");
        }
    }
};

}  // namespace

extern "C" int liminal_virtual_midi_create(
    void** handle,
    char* error,
    std::size_t error_capacity) {
    if (handle == nullptr) {
        copy_text("Virtual MIDI handle destination is null", error, error_capacity);
        return LIMINAL_VIRTUAL_MIDI_CREATION_FAILED;
    }
    *handle = nullptr;
    auto port = std::make_unique<VirtualMidiPort>();
    {
        std::unique_lock lock(port->mutex);
        port->changed.wait(lock, [&port] { return port->initialized; });
        if (port->state != LIMINAL_VIRTUAL_MIDI_OK) {
            const auto result = port->state;
            const auto message = port->error;
            lock.unlock();
            port.reset();
            copy_text(message, error, error_capacity);
            return result;
        }
    }
    *handle = port.release();
    return LIMINAL_VIRTUAL_MIDI_OK;
}

extern "C" void liminal_virtual_midi_destroy(void* handle) {
    delete static_cast<VirtualMidiPort*>(handle);
}

extern "C" int liminal_virtual_midi_send(
    void* handle,
    const std::uint8_t* message,
    std::size_t message_length,
    char* error,
    std::size_t error_capacity) {
    auto* port = static_cast<VirtualMidiPort*>(handle);
    if (port == nullptr) {
        copy_text("LIMINAL virtual MIDI endpoint is not initialized", error, error_capacity);
        return LIMINAL_VIRTUAL_MIDI_CONNECTION_FAILED;
    }
    int conversion_result = LIMINAL_VIRTUAL_MIDI_OK;
    const auto word = midi1_ump_word(message, message_length, conversion_result);
    if (conversion_result != LIMINAL_VIRTUAL_MIDI_OK) {
        copy_text("Unsupported or malformed MIDI 1.0 message", error, error_capacity);
        return conversion_result;
    }

    {
        std::lock_guard lock(port->mutex);
        if (port->state != LIMINAL_VIRTUAL_MIDI_OK) {
            copy_text(port->error, error, error_capacity);
            return port->state;
        }
        if (port->queue.size() >= kQueueCapacity) {
            copy_text("LIMINAL virtual MIDI queue is full", error, error_capacity);
            return LIMINAL_VIRTUAL_MIDI_QUEUE_FULL;
        }
        port->queue.push_back(word);
    }
    port->changed.notify_one();
    return LIMINAL_VIRTUAL_MIDI_OK;
}

extern "C" int liminal_virtual_midi_client_endpoint_id(
    void* handle,
    char* value,
    std::size_t value_capacity) {
    auto* port = static_cast<VirtualMidiPort*>(handle);
    if (port == nullptr) {
        return LIMINAL_VIRTUAL_MIDI_CONNECTION_FAILED;
    }
    std::lock_guard lock(port->mutex);
    copy_text(port->client_endpoint_id, value, value_capacity);
    return port->state;
}
