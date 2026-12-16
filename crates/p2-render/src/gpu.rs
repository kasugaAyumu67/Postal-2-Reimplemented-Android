pub(crate) mod shaders;
pub(crate) mod screen_pass;
pub(crate) mod stage_encoder;
pub(crate) mod slot_buffer;
pub(crate) mod preprocess_reuse;
pub(crate) mod sampler_refresh;
pub mod compiling;
pub(crate) mod driver_cache;

/// Whether this build creates compute pipelines at all.
///
/// Off on Android: the Mali-G925 driver (r49p1) crashes with SIGSEGV inside `vkCreateComputePipelines`,
/// and the crashing shader is not identifiable from the logs. With it off, no compute pipeline is built,
/// and every compute user already skips itself when its pipeline is missing. The rendering paths that
/// need compute (lamp shadows, lamp bins, liquids, particles, bloom, world culling) are then not drawn
/// on Android; the world still draws through its non-chunked path.
pub const COMPUTE_ENABLED: bool = !cfg!(target_os = "android");
