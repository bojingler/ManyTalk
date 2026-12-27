"The runtime layout these kernel sources are written for (mt_core::layout::RUNTIME_LAYOUT_VERSION).
A binary of another layout does not build them, since their methods read slots that have another
meaning there. A change of the layout changes this number in the same commit (ADR-005). A binary
from before this file refuses it as a file it does not know."
RuntimeLayout { #version : 16 }
