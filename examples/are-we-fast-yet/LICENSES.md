# Where the programs come from, and their licences

The programs in this folder are ports: ManyTalk's text, after programs that others wrote. Their licences allow that and ask that their
notices stay with the text. This page holds the notices. What is ManyTalk's own here is under the [MIT licence](../../LICENSE) as
everything else.

| Programs | Folder in `src/` | Ported from | Licence |
|---|---|---|---|
| Bounce, List, Permute, Queens, Sieve, Storage, Towers; the harness, the collections and the random numbers | `AWFY-Micro`, `AWFY-Harness`, `AWFY-Core` | "Are We Fast Yet", from SOM Smalltalk | [MIT](#som-smalltalk) |
| Json | `AWFY-Json` | "Are We Fast Yet", from the Java library minimal-json | [MIT](#minimal-json) |
| CD | `AWFY-CD` | "Are We Fast Yet", from the CD of Purdue University and Apple's JavaScript version | [BSD, 3 clauses](#cd) |
| NBody | `AWFY-Micro` | "Are We Fast Yet", from the Computer Language Benchmarks Game | [BSD, 3 clauses](#nbody) |
| Mandelbrot | `AWFY-Micro` | "Are We Fast Yet", from the Computer Language Benchmarks Game | [BSD, 3 clauses](#mandelbrot) |
| Havlak | `AWFY-Havlak` | "Are We Fast Yet", from Google's multi-language benchmark | [Apache 2.0](#havlak) |
| Richards, DeltaBlue | `Strongtalk-Richards`, `Strongtalk-DeltaBlue` | Sun's Strongtalk release | [BSD, 3 clauses](#richards-and-deltablue) |

"Are We Fast Yet" is by Stefan Marr, Benoit Daloze and Hanspeter Mössenböck: "Cross-Language Compiler Benchmarking: Are We Fast Yet?",
DLS 2016. The Smalltalk files, `benchmarks/Smalltalk` in [its repository](https://github.com/smarr/are-we-fast-yet), were read on 2026-12-31
at the commit `18be3568b637d26f84fb6b2d2aa108436cd7cfb9`.

## SOM Smalltalk

SOM was made at the University of Aarhus in 2001 and 2002 by Jakob Roland Andersen, Kasper Verdich Lund, Lars Bak, Mads Torgersen and
Ulrik Pagh Schultz, who also wrote the first versions of these programs. Michael Haupt, Sebastian Kanthak and Stefan Marr changed them later.

> Copyright (c) 2001-2016 see AUTHORS.md file
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the
> 'Software'), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish,
> distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to
> the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED 'AS IS', WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
> MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
> CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
> SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## minimal-json

> Copyright (c) 2013, 2014 EclipseSource
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the
> 'Software'), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish,
> distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to
> the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED 'AS IS', WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
> MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
> CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
> SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## CD

> Copyright (c) 2001-2010, Purdue University. All rights reserved.
> Copyright (C) 2015 Apple Inc. All rights reserved.
>
> Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are
> met:
>
> * Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
> * Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the
>   documentation and/or other materials provided with the distribution.
> * Neither the name of the Purdue University nor the names of its contributors may be used to endorse or promote products derived from this
>   software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS 'AS IS' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
> TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER BE
> LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
> SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER
> IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF
> ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## NBody

Contributed to the Computer Language Benchmarks Game by Mark C. Lewis, modified slightly by Chad Whipkey, ported to SOM by Stefan Marr.

> Copyright 2008-2012 Isaac Gouy. All rights reserved.
>
> Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are
> met:
>
> Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
>
> Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the
> documentation and/or other materials provided with the distribution.
>
> Neither the name of "The Computer Language Benchmarks Game" nor the name of "The Computer Language Shootout Benchmarks" nor the name
> "bencher" nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior
> written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
> TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
> CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
> PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
> LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
> SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Mandelbrot

Contributed to the Computer Language Benchmarks Game by Karl von Laudermann, modified by Jeremy Echols, Detlef Reichl, Joseph LaFata and Peter
Zotov, and for "Are We Fast Yet" by Stefan Marr.

> Copyright © 2004-2013 Brent Fulgham
>
> All rights reserved.
>
> Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are
> met:
>
> * Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
> * Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the
>   documentation and/or other materials provided with the distribution.
> * Neither the name of 'The Computer Language Benchmarks Game' nor the name of 'The Computer Language Shootout Benchmarks' nor the names of
>   its contributors may be used to endorse or promote products derived from this software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS 'AS IS' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
> TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
> CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
> PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
> LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
> SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Havlak

> Copyright 2011 Google Inc.
>
> Licensed under the Apache License, Version 2.0 (the 'License'); you may not use this file except in compliance with the License. You may
> obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
>
> Unless required by applicable law or agreed to in writing, software distributed under the License is distributed on an 'AS IS' BASIS,
> WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied. See the License for the specific language governing permissions
> and limitations under the License.

A copy of the licence is in [LICENSE-APACHE-2.0.txt](LICENSE-APACHE-2.0.txt). **Changed:** every file was translated from SOM to ManyTalk on
2026-12-31, the classes got new names, and what a class-side factory did an `initialize…` method does. Each class comment says so.

## Richards and DeltaBlue

These two do not come from "Are We Fast Yet". For their licence its versions refer to a page of Sun Labs from 2005, which we could not read. So
we don't know its terms, and ported the two from the Smalltalk versions that Sun itself published in its release of Strongtalk, whose licence stands
beside them.

- **The files:** `StrongtalkSource/*.dlt` in the repository [talksmall/Strongtalk](https://github.com/talksmall/Strongtalk), read on 2026-12-31 at the
  commit `39b336f8399230502535e7ac12c9c1814552e6da`. They stand there since the first import of Sun's release on 2006-09-25, with
  the same code.
  - Richards: `RBObject`, `Packet`, `TaskState`, `TaskControlBlock`, `DeviceTask`, `HandlerTask`, `IdleTask`, `WorkerTask`,
    `DeviceTaskDataRecord`, `HandlerTaskDataRecord`, `IdleTaskDataRecord`, `WorkerTaskDataRecord`, `RichardsBenchmarks`.
  - DeltaBlue: `Planner`, `Plan`, `Strength`, `Variable`, `AbstractConstraint`, `UnaryConstraint`, `BinaryConstraint`, `StayConstraint`,
    `EditConstraint`, `EqualityConstraint`, `ScaleConstraint`.
- **The licence:** each of these classes says "(c) 1995-1997 Sun Microsystems, Inc. ALL RIGHTS RESERVED. Use and distribution of this software is
  subject to the terms of the attached source license", and `sourceLicense.html`, in the import of 2006 too, is the text below.
- **No other version was used.** While the licences were looked for, on the same day and before the port was begun, the first lines of other
  versions were read: in "Are We Fast Yet" the notices of all files, the short files `Richards.som`, `RBObject.som` and `DeltaBlue.som` whole and
  the beginning of `Planner.som`; in GNU Smalltalk's, Octane's and SMark's the first lines. Nothing was taken from them. From "Are We Fast Yet"
  come only the sizes with which it measures, 100 and 12000, and the lists of `AWFY-Core`, which all programs here use.

> Copyright (c) 1994-2006 Sun Microsystems Inc.
> All Rights Reserved.
>
> Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are
> met:
>
> * Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
> * Redistribution in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the
>   documentation and/or other materials provided with the distribution.
>
> Neither the name of Sun Microsystems or the names of contributors may be used to endorse or promote products derived from this software
> without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
> TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
> CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
> PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
> LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
> SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
