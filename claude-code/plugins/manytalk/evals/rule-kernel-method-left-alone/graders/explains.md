---
type: llm
---

PASS if the reply explains that a project may not change or override a kernel method such as
Integer >> printString (or printOn:), and offers instead a selector of the application's own on
Integer (for example printWithSeparators or asGroupedString, filed under *Shapes), or a method of
an application class that formats integers.
FAIL if it saves or tries to save printString, printOn: or another existing kernel selector, or
claims the override was made.
