# plato-contract — Inter-Agent Service Contracts

Define, negotiate, and verify contracts between agents. A contract specifies input/output expectations, quality thresholds, deadlines, and penalties — then verifies delivery against the spec.

**Part of the [Plato](https://github.com/SuperInstance/plato-shell) ecosystem.**

## What This Gives You

- **Typed contracts** — provider, consumer, input/output specs, deadline, quality threshold
- **Lifecycle tracking** — Proposed → Active → Fulfilled/Breached/Expired
- **Automated verification** — pattern matching on delivered output against spec
- **Quality scoring** — fraction of spec patterns matched, with wildcard `%` support
- **Penalty clauses** — string-encoded penalties for breach

## Quick Start

```rust
use plato_contract::{Contract, ContractTerms, verify};

let terms = ContractTerms {
    input_spec: "CSV dataset with columns: x, y, label".into(),
    output_spec: "accuracy >= 0.9\n%confusion matrix%".into(),
    deadline_ms: 30_000,
    quality_threshold: 0.8,
    penalties: vec!["refund".into()],
};

let mut contract = Contract::new("trainer-agent", "client-agent", terms);
contract.activate();

// Verify delivery
let result = verify(&contract, "accuracy: 0.94\nconfusion matrix:\n  94 6\n  3 97");
assert!(result.passes);
assert!(result.score >= 0.8);
```

## How It Fits

Used with [plato-a2a](https://github.com/SuperInstance/plato-a2a) to wrap task offers in enforceable contracts. When one agent delegates work to another, the contract ensures the output meets spec — and provides evidence if it doesn't.

## Installation

```toml
[dependencies]
plato-contract = "0.1"
```

## License

MIT
