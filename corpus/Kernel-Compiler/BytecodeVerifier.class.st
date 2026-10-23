"I will verify a MethodModel before it is assembled (ADR-005; ADR-021 B.1, B.2), the mirror of
mt_bytecode::verifier: the operand-stack depth against maxStack, literal indices within the frame,
scope levels and slot indices within the chain, jump targets on instruction boundaries, no store
into an argument or binding slot, every block's manifest exact — the same verdicts as the Rust
verifier, which re-verifies at assembly (compiledMethodAssemble, the verifier of record: the image
never installs code the Rust verifier has not accepted). A skeleton in slice WS-B6.1, which fixed the
models I read and the opcode table (Bytecodes); slice WS-B6.2 builds me, with BytecodeVerifierTest's
rejections and the verifier parity of the fixpoint (B.4)."
Class {
	#name : #BytecodeVerifier,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}
