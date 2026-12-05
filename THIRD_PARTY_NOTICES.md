# Third-party notices

FragmentColor is released under the MIT License, in [LICENSE.md](LICENSE.md). Some shaders in its registry, under `docs/website/public/shaders/`, port code by other authors to WGSL, and a few fit colormaps to data that others published. Native builds compile these shaders in, and <https://fragmentcolor.org/shaders/> serves them to the web build.

Each section below names one outside author or copyright holder, the work FragmentColor draws on, and the registry files that hold it. Those files name their source in their header. Where a license asks for its notice to travel with every copy, the section carries that notice in full, and the Apache License 2.0 text closes the file.

The Python wheels, the Android AAR, the npm package and the iOS xcframework zip also carry `DEPENDENCY_NOTICES.md`. cargo-about writes it when CI builds those packages, with the license of every Rust crate they link.

## David Hoskins

[Hash without Sine](https://www.shadertoy.com/view/4djSRW), under the MIT License. FragmentColor uses its 2014 MIT revision, the one that adds `33.33`.

The hash files port it: `hash/hash11.wgsl`, `hash/hash12.wgsl`, `hash/hash13.wgsl`, `hash/hash21.wgsl`, `hash/hash22.wgsl`, `hash/hash23.wgsl` and `hash/hash33.wgsl`. These files hold a copy as a private helper: `noise/curl2.wgsl`, `noise/fbm2.wgsl`, `noise/fbm3.wgsl`, `noise/gradient2.wgsl`, `noise/ridged2.wgsl`, `noise/turbulence2.wgsl`, `noise/value2.wgsl`, `noise/value3.wgsl`, `noise/worley2.wgsl`, `pattern/truchet.wgsl` and `postfx/film_grain.wgsl`.

```text
Copyright (c) 2014 David Hoskins.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Inigo Quilez

Code from the articles of Inigo Quilez, whose [articles page](https://iquilezles.org/articles/) puts their code snippets under the MIT License, and from his Shadertoy hash:

- [2D distance functions](https://iquilezles.org/articles/distfunctions2d/): `sdf2d/equilateral_triangle.wgsl`, `sdf2d/heart.wgsl`, `sdf2d/hexagon.wgsl`, `sdf2d/pie.wgsl`, `sdf2d/rhombus.wgsl`, `sdf2d/rounded_box.wgsl`, `sdf2d/star.wgsl` and `sdf2d/trapezoid.wgsl`.
- [Distance functions](https://iquilezles.org/articles/distfunctions/): `sdf/ellipsoid.wgsl`, `sdf/hexagonal_prism.wgsl` and `sdf/octahedron.wgsl`.
- [Ray-surface intersectors](https://iquilezles.org/articles/intersectors/): `intersect/ray_capsule.wgsl`.
- [Integer Hash - I](https://www.shadertoy.com/view/llGSzw), whose constants come from Hugo Elias: `hash/iqint1.wgsl`.

```text
Copyright (c) Inigo Quilez
Copyright (c) 2017 Inigo Quilez

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Ashima Arts

[webgl-noise](https://github.com/ashima/webgl-noise), by Ian McEwan of Ashima Arts, under the MIT License. `noise/simplex2.wgsl` ports its 2D simplex noise, `noise2D.glsl`, in the 2011 form whose `permute` adds `1.0`.

```text
Copyright (C) 2011 by Ashima Arts (Simplex noise)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## Melissa O'Neill and the PCG Project contributors

[PCG](https://www.pcg-random.org), under the Apache License 2.0 or the MIT License, at the user's option. FragmentColor takes it under the MIT License. `hash/pcg.wgsl` ports one step of the 32-bit generator in [pcg-c](https://github.com/imneme/pcg-c), with its default multiplier and increment, followed by its `rxs_m_xs` output function.

```text
Copyright 2014-2019 Melissa O'Neill <oneill@pcg-random.org>,
                    and the PCG Project contributors.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Mark Jarzynski and Marc Olano

Mark Jarzynski and Marc Olano, [Hash Functions for GPU Rendering](https://jcgt.org/published/0009/03/02/), Journal of Computer Graphics Techniques, vol. 9, no. 3, 20-38, 2020. `hash/pcg2d.wgsl` and `hash/pcg3d.wgsl` port the paper's `pcg2d` and `pcg3d`, and `hash/pcg.wgsl` follows its GPU form of the PCG hash.

The article is copyright (c) 2020 Mark Jarzynski and Marc Olano, under the Creative Commons CC BY-ND 3.0 license. It states no separate license for the code it lists. This section credits the authors.

## Google LLC

The [Turbo colormap polynomial approximation](https://gist.github.com/mikhailov-work/0d177465a8151eb6ede1768d51d476c7), under the Apache License 2.0. Anton Mikhailov designed the colormap, and Ruofei Du wrote the GLSL approximation. `gradient/turbo.wgsl` ports it to WGSL in Horner form and clamps its output to [0, 1].

```text
Copyright 2019 Google LLC.
SPDX-License-Identifier: Apache-2.0
```

## Cynthia Brewer, Mark Harrower, and The Pennsylvania State University

The [ColorBrewer](https://colorbrewer2.org) color schemes, under the Apache License 2.0. `gradient/spectral.wgsl` blends the 11 colors of its Spectral scheme.

```text
Copyright (c) 2002 Cynthia Brewer, Mark Harrower, and The Pennsylvania State University.

This product includes color specifications and designs developed by
Cynthia Brewer (http://colorbrewer.org/).
```

## Nathaniel J. Smith, Stefan van der Walt and Eric Firing

The matplotlib colormaps magma, inferno, plasma and viridis, from [BIDS/colormap](https://github.com/BIDS/colormap). Nathaniel J. Smith and Stefan van der Walt made all four, with Eric Firing on viridis, and released them under the CC0 1.0 public domain dedication. `gradient/magma.wgsl`, `gradient/inferno.wgsl`, `gradient/plasma.wgsl` and `gradient/viridis.wgsl` hold FragmentColor's own polynomial fits to that data.

CC0 asks for no notice. The authors ask for credit, which this section gives.

## Jamie R. Nuñez, Christopher R. Anderton and Ryan S. Renslow

The cividis colormap, from [Optimizing colormaps with consideration for color vision deficiency to enable accurate interpretation of scientific data](https://doi.org/10.1371/journal.pone.0199239), PLOS ONE 13(7): e0199239, 2018. The article and its colormap data are under the CC0 1.0 public domain dedication, and matplotlib ships the same data. `gradient/cividis.wgsl` holds FragmentColor's own polynomial fit to it, and this section credits the authors.

## Apache License 2.0

`gradient/turbo.wgsl` and `gradient/spectral.wgsl` are under this license.

```text
                              Apache License
                        Version 2.0, January 2004
                     http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

   "License" shall mean the terms and conditions for use, reproduction,
   and distribution as defined by Sections 1 through 9 of this document.

   "Licensor" shall mean the copyright owner or entity authorized by
   the copyright owner that is granting the License.

   "Legal Entity" shall mean the union of the acting entity and all
   other entities that control, are controlled by, or are under common
   control with that entity. For the purposes of this definition,
   "control" means (i) the power, direct or indirect, to cause the
   direction or management of such entity, whether by contract or
   otherwise, or (ii) ownership of fifty percent (50%) or more of the
   outstanding shares, or (iii) beneficial ownership of such entity.

   "You" (or "Your") shall mean an individual or Legal Entity
   exercising permissions granted by this License.

   "Source" form shall mean the preferred form for making modifications,
   including but not limited to software source code, documentation
   source, and configuration files.

   "Object" form shall mean any form resulting from mechanical
   transformation or translation of a Source form, including but
   not limited to compiled object code, generated documentation,
   and conversions to other media types.

   "Work" shall mean the work of authorship, whether in Source or
   Object form, made available under the License, as indicated by a
   copyright notice that is included in or attached to the work
   (an example is provided in the Appendix below).

   "Derivative Works" shall mean any work, whether in Source or Object
   form, that is based on (or derived from) the Work and for which the
   editorial revisions, annotations, elaborations, or other modifications
   represent, as a whole, an original work of authorship. For the purposes
   of this License, Derivative Works shall not include works that remain
   separable from, or merely link (or bind by name) to the interfaces of,
   the Work and Derivative Works thereof.

   "Contribution" shall mean any work of authorship, including
   the original version of the Work and any modifications or additions
   to that Work or Derivative Works thereof, that is intentionally
   submitted to Licensor for inclusion in the Work by the copyright owner
   or by an individual or Legal Entity authorized to submit on behalf of
   the copyright owner. For the purposes of this definition, "submitted"
   means any form of electronic, verbal, or written communication sent
   to the Licensor or its representatives, including but not limited to
   communication on electronic mailing lists, source code control systems,
   and issue tracking systems that are managed by, or on behalf of, the
   Licensor for the purpose of discussing and improving the Work, but
   excluding communication that is conspicuously marked or otherwise
   designated in writing by the copyright owner as "Not a Contribution."

   "Contributor" shall mean Licensor and any individual or Legal Entity
   on behalf of whom a Contribution has been received by Licensor and
   subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   copyright license to reproduce, prepare Derivative Works of,
   publicly display, publicly perform, sublicense, and distribute the
   Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   (except as stated in this section) patent license to make, have made,
   use, offer to sell, sell, import, and otherwise transfer the Work,
   where such license applies only to those patent claims licensable
   by such Contributor that are necessarily infringed by their
   Contribution(s) alone or by combination of their Contribution(s)
   with the Work to which such Contribution(s) was submitted. If You
   institute patent litigation against any entity (including a
   cross-claim or counterclaim in a lawsuit) alleging that the Work
   or a Contribution incorporated within the Work constitutes direct
   or contributory patent infringement, then any patent licenses
   granted to You under this License for that Work shall terminate
   as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the
   Work or Derivative Works thereof in any medium, with or without
   modifications, and in Source or Object form, provided that You
   meet the following conditions:

   (a) You must give any other recipients of the Work or
       Derivative Works a copy of this License; and

   (b) You must cause any modified files to carry prominent notices
       stating that You changed the files; and

   (c) You must retain, in the Source form of any Derivative Works
       that You distribute, all copyright, patent, trademark, and
       attribution notices from the Source form of the Work,
       excluding those notices that do not pertain to any part of
       the Derivative Works; and

   (d) If the Work includes a "NOTICE" text file as part of its
       distribution, then any Derivative Works that You distribute must
       include a readable copy of the attribution notices contained
       within such NOTICE file, excluding those notices that do not
       pertain to any part of the Derivative Works, in at least one
       of the following places: within a NOTICE text file distributed
       as part of the Derivative Works; within the Source form or
       documentation, if provided along with the Derivative Works; or,
       within a display generated by the Derivative Works, if and
       wherever such third-party notices normally appear. The contents
       of the NOTICE file are for informational purposes only and
       do not modify the License. You may add Your own attribution
       notices within Derivative Works that You distribute, alongside
       or as an addendum to the NOTICE text from the Work, provided
       that such additional attribution notices cannot be construed
       as modifying the License.

   You may add Your own copyright statement to Your modifications and
   may provide additional or different license terms and conditions
   for use, reproduction, or distribution of Your modifications, or
   for any such Derivative Works as a whole, provided Your use,
   reproduction, and distribution of the Work otherwise complies with
   the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise,
   any Contribution intentionally submitted for inclusion in the Work
   by You to the Licensor shall be under the terms and conditions of
   this License, without any additional terms or conditions.
   Notwithstanding the above, nothing herein shall supersede or modify
   the terms of any separate license agreement you may have executed
   with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade
   names, trademarks, service marks, or product names of the Licensor,
   except as required for reasonable and customary use in describing the
   origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or
   agreed to in writing, Licensor provides the Work (and each
   Contributor provides its Contributions) on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
   implied, including, without limitation, any warranties or conditions
   of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
   PARTICULAR PURPOSE. You are solely responsible for determining the
   appropriateness of using or redistributing the Work and assume any
   risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory,
   whether in tort (including negligence), contract, or otherwise,
   unless required by applicable law (such as deliberate and grossly
   negligent acts) or agreed to in writing, shall any Contributor be
   liable to You for damages, including any direct, indirect, special,
   incidental, or consequential damages of any character arising as a
   result of this License or out of the use or inability to use the
   Work (including but not limited to damages for loss of goodwill,
   work stoppage, computer failure or malfunction, or any and all
   other commercial damages or losses), even if such Contributor
   has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing
   the Work or Derivative Works thereof, You may choose to offer,
   and charge a fee for, acceptance of support, warranty, indemnity,
   or other liability obligations and/or rights consistent with this
   License. However, in accepting such obligations, You may act only
   on Your own behalf and on Your sole responsibility, not on behalf
   of any other Contributor, and only if You agree to indemnify,
   defend, and hold each Contributor harmless for any liability
   incurred by, or claims asserted against, such Contributor by reason
   of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS
```
