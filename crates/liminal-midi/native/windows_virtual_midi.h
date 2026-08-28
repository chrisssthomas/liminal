#pragma once

#include <cstddef>
#include <cstdint>

extern "C" {

enum LiminalVirtualMidiResult {
    LIMINAL_VIRTUAL_MIDI_OK = 0,
    LIMINAL_VIRTUAL_MIDI_RUNTIME_MISSING = 1,
    LIMINAL_VIRTUAL_MIDI_SERVICE_UNAVAILABLE = 2,
    LIMINAL_VIRTUAL_MIDI_TRANSPORT_UNAVAILABLE = 3,
    LIMINAL_VIRTUAL_MIDI_CREATION_FAILED = 4,
    LIMINAL_VIRTUAL_MIDI_CONNECTION_FAILED = 5,
    LIMINAL_VIRTUAL_MIDI_SEND_FAILED = 6,
    LIMINAL_VIRTUAL_MIDI_QUEUE_FULL = 7,
    LIMINAL_VIRTUAL_MIDI_INVALID_MESSAGE = 8,
};

int liminal_virtual_midi_create(void** handle, char* error, std::size_t error_capacity);
void liminal_virtual_midi_destroy(void* handle);
int liminal_virtual_midi_send(
    void* handle,
    const std::uint8_t* message,
    std::size_t message_length,
    char* error,
    std::size_t error_capacity);
int liminal_virtual_midi_client_endpoint_id(
    void* handle,
    char* value,
    std::size_t value_capacity);

}
