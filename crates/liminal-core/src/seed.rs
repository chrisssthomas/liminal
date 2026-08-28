pub fn derive_seed(root_seed: u64, scope: &[&[u8]]) -> u64 {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"liminal-seed-v1\0");
    hasher.update(&root_seed.to_le_bytes());
    for component in scope {
        hasher.update(&(component.len() as u64).to_le_bytes());
        hasher.update(component);
    }
    let bytes = hasher.finalize();
    u64::from_le_bytes(
        bytes.as_bytes()[..8]
            .try_into()
            .expect("BLAKE3 prefix is eight bytes"),
    )
}
