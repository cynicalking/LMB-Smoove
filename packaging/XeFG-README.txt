Intel XeFG in the place of DLSS frame generation, for LMB Smoove
===============================================================

For RTX 40 and 50 cards. Unpack this archive over the LMB Smoove folder, so that
dxgi.dll lands in bin beside larp-znver5.exe. Leave the frame generation backend in the
launcher on Auto; the page "Upscaling & frames" then says "Intel XeFG".

Back to DLSS: set FGNvngxReplacement=None in bin\OptiScaler.ini, or delete
bin\dxgi.dll. Do not use both this and another dxgi.dll mod.

What is in it, all unchanged by us but for the settings in OptiScaler.ini:

  bin\dxgi.dll                       OptiScaler 10.0.1-dev, 43c528c9 (2026-12-28)
      GPL-3.0   https://github.com/optiscaler/OptiScaler/tree/43c528c9
  bin\OptiScaler\custom\dlssg-to-xefg-vlck   dlssg-to-xefg Build 29+vlck v18.2
      by Valarck, after FakeMichau's dlssg-to-xefg   GPL-3.0
      https://github.com/Valarck82/xefg-FakeMichau-tuned-by-Valarck/tree/build-29+vlck-v18.2
      https://github.com/FakeMichau/dlssg-to-xefg
  bin\OptiScaler\libxess*.dll, libxell.dll    Intel XeSS SDK
      Intel's licence   https://github.com/intel/xess
  bin\OptiScaler\amd_fidelityfx_*.dll         AMD FidelityFX SDK
      MIT   https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK
  bin\OptiScaler\D3D12_OptiScaler\D3D12Core.dll   Microsoft Agility SDK
      Microsoft's licence   https://www.nuget.org/packages/Microsoft.Direct3D.D3D12

The text of the GPL-3.0 is in bin\OptiScaler\LICENSE.txt. The newest versions are
at the addresses above.
