# OpenFX clip-negotiation safety hotfix — R09.1

- Revision: `CC-OFX-SAFE-NEGOTIATION-R09.1`.
- Based on `CC-OFX-COMPONENTS-R09`.
- Operator report: OFX execution now hangs, then ComposeCraft crashes. No Windows dump or stack trace supplied.

## Analysis

R09 replaced clip-level validation in `nfx_check_clip_preferences()` with a host-wide capability check. This permits a requested one-channel Alpha buffer even when the clip descriptor only advertised RGBA. The host then changes `clip->components` and packs its output to one channel. A plugin relying on its declared channel layout can write beyond that allocation. This is a credible memory-corruption risk, not proof of the specific Windows crash.

## Mitigation

Require both host support and clip-advertised support before allocating buffers or invoking render. Distinguish unknown/host-unsupported formats from layouts not declared by the clip. Keep compliant Alpha/RGB fixtures working and update the unadvertised fixture to require a safe error. Maintain R08 OFX runtime tracing.

This prevents the newly introduced unsupported negotiation path; `eu.gmic.Chessboard` may still refuse to render if it requests Alpha without declaring it. A long-term solution requires plugin-specific interoperability work plus an external worker process to keep third-party crashes out of the GUI.
