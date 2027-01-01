use std::collections::HashMap;

// ── IDs ──────────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OfferId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContractId(pub String);

// ── Status ───────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq)]
pub enum ContractStatus {
    Proposed,
    Active,
    Fulfilled,
    Breached,
    Expired,
}

// ── Terms ────────────────────────────────────────────────────────────
#[derive(Debug, Clone)]
pub struct ContractTerms {
    pub input_spec: String,
    pub output_spec: String,
    pub deadline_ms: u64,
    pub quality_threshold: f64,
    pub penalties: Vec<String>,
}

// ── Contract ─────────────────────────────────────────────────────────
#[derive(Debug, Clone)]
pub struct Contract {
    pub id: Option<ContractId>,
    pub provider: String,
    pub consumer: String,
    pub terms: ContractTerms,
    pub status: ContractStatus,
}

impl Contract {
    pub fn new(provider: &str, consumer: &str, terms: ContractTerms) -> Self {
        Contract {
            id: None,
            provider: provider.to_string(),
            consumer: consumer.to_string(),
            terms,
            status: ContractStatus::Proposed,
        }
    }
}

// ── Verification ─────────────────────────────────────────────────────
#[derive(Debug, Clone)]
pub struct VerificationResult {
    pub passes: bool,
    pub score: f64,
    pub issues: Vec<String>,
}

/// Verify that delivered output matches the contract's output_spec.
///
/// Scoring: fraction of spec patterns found in the delivered output.
/// A "pattern" is each non-empty line of output_spec; if it contains a `%`
/// wildcard it is treated as a substring pattern (`%` → `.*`), otherwise
/// exact substring match.
pub fn verify(contract: &Contract, delivered: &str) -> VerificationResult {
    let spec = &contract.terms.output_spec;
    let threshold = contract.terms.quality_threshold;

    let patterns: Vec<&str> = spec.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut issues: Vec<String> = Vec::new();

    if patterns.is_empty() {
        return VerificationResult {
            passes: 1.0 >= threshold,
            score: 1.0,
            issues,
        };
    }

    let mut matched = 0usize;
    for pat in &patterns {
        let found = if pat.contains('%') {
            let regex_pat = pat.replace('%', ".*");
            delivered.lines().any(|line| {
                line.contains(&regex_pat.replace(".*", "")) || {
                    // Simple wildcard: check if the non-wildcard fragments all appear
                    let fragments: Vec<&str> = pat.split('%').filter(|f| !f.is_empty()).collect();
                    fragments.iter().all(|f| delivered.contains(f))
                }
            })
        } else {
            delivered.contains(pat)
        };
        if found {
            matched += 1;
        } else {
            issues.push(format!("Pattern not matched: \"{}\"", pat));
        }
    }

    let score = matched as f64 / patterns.len() as f64;
    let passes = score >= threshold;

    if !passes {
        issues.push(format!(
            "Score {:.2} below threshold {:.2}",
            score, threshold
        ));
    }

    VerificationResult {
        passes,
        score,
        issues,
    }
}

// ── Negotiation ──────────────────────────────────────────────────────
#[derive(Debug, Clone)]
struct PendingOffer {
    id: OfferId,
    contract: Contract,
    proposer: String, // "provider" or "consumer"
}

pub struct ContractNegotiation {
    pending: HashMap<OfferId, PendingOffer>,
    next_id: u64,
}

impl Default for ContractNegotiation {
    fn default() -> Self {
        Self::new()
    }
}

impl ContractNegotiation {
    pub fn new() -> Self {
        ContractNegotiation {
            pending: HashMap::new(),
            next_id: 0,
        }
    }

    fn alloc_offer_id(&mut self) -> OfferId {
        let id = OfferId(format!("offer-{}", self.next_id));
        self.next_id += 1;
        id
    }

    /// Submit an initial offer. Returns the OfferId.
    pub fn offer(&mut self, contract: Contract) -> OfferId {
        let id = self.alloc_offer_id();
        self.pending.insert(
            id.clone(),
            PendingOffer {
                id: id.clone(),
                contract,
                proposer: "provider".to_string(),
            },
        );
        id
    }

    /// Human-readable provenance of a pending offer: which OfferId and
    /// which side proposed it. Keeps the id/proposer fields meaningful.
    pub fn describe_offer(&self, offer_id: &OfferId) -> Option<String> {
        self.pending
            .get(offer_id)
            .map(|o| format!("offer {} from {}", o.id.0, o.proposer))
    }

    /// Counter an existing offer with modified terms. Returns a new OfferId.
    pub fn counter(&mut self, offer_id: &OfferId, modified_terms: ContractTerms) -> OfferId {
        if let Some(existing) = self.pending.remove(offer_id) {
            let new_id = self.alloc_offer_id();
            let mut contract = existing.contract;
            contract.terms = modified_terms;
            self.pending.insert(
                new_id.clone(),
                PendingOffer {
                    id: new_id.clone(),
                    contract,
                    proposer: "consumer".to_string(),
                },
            );
            new_id
        } else {
            let new_id = self.alloc_offer_id();
            let contract = Contract::new("", "", modified_terms);
            self.pending.insert(
                new_id.clone(),
                PendingOffer {
                    id: new_id.clone(),
                    contract,
                    proposer: "consumer".to_string(),
                },
            );
            new_id
        }
    }

    /// Accept an offer — returns the finalized Contract with a ContractId.
    pub fn accept(&mut self, offer_id: &OfferId) -> Option<Contract> {
        self.pending.remove(offer_id).map(|mut p| {
            p.contract.status = ContractStatus::Active;
            p.contract.id = Some(ContractId(format!("contract-{}", p.contract.provider)));
            p.contract
        })
    }

    /// Reject an offer with a reason.
    pub fn reject(&mut self, offer_id: &OfferId, _reason: &str) -> Option<Contract> {
        self.pending.remove(offer_id).map(|p| p.contract)
    }
}

// ── Registry ─────────────────────────────────────────────────────────
pub struct ContractRegistry {
    contracts: HashMap<ContractId, Contract>,
    next_id: u64,
}

impl Default for ContractRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ContractRegistry {
    pub fn new() -> Self {
        ContractRegistry {
            contracts: HashMap::new(),
            next_id: 0,
        }
    }

    pub fn register(&mut self, mut contract: Contract) -> ContractId {
        let id = ContractId(format!("c-{}", self.next_id));
        self.next_id += 1;
        contract.id = Some(id.clone());
        if contract.status == ContractStatus::Proposed {
            contract.status = ContractStatus::Active;
        }
        self.contracts.insert(id.clone(), contract);
        id
    }

    pub fn get(&self, id: &ContractId) -> Option<&Contract> {
        self.contracts.get(id)
    }

    pub fn active_for(&self, agent: &str) -> Vec<&Contract> {
        self.contracts
            .values()
            .filter(|c| {
                (c.provider == agent || c.consumer == agent) && c.status == ContractStatus::Active
            })
            .collect()
    }

    /// Check for expired contracts. Returns IDs of contracts marked expired.
    pub fn check_expired(&mut self, now_ms: u64) -> Vec<ContractId> {
        let mut expired = Vec::new();
        for (id, contract) in self.contracts.iter_mut() {
            if contract.status == ContractStatus::Active && now_ms > contract.terms.deadline_ms {
                contract.status = ContractStatus::Expired;
                expired.push(id.clone());
            }
        }
        expired
    }

    pub fn get_mut(&mut self, id: &ContractId) -> Option<&mut Contract> {
        self.contracts.get_mut(id)
    }
}

// ── Tests ────────────────────────────────────────────────────────────
#[cfg(test)]
mod tests {
    use super::*;

    fn sample_terms() -> ContractTerms {
        ContractTerms {
            input_spec: "raw data".to_string(),
            output_spec: "processed result".to_string(),
            deadline_ms: 10000,
            quality_threshold: 0.8,
            penalties: vec!["refund".to_string()],
        }
    }

    fn sample_terms_with_deadline(deadline_ms: u64) -> ContractTerms {
        ContractTerms {
            deadline_ms,
            ..sample_terms()
        }
    }

    #[test]
    fn test_create_contract() {
        let c = Contract::new("agent-a", "agent-b", sample_terms());
        assert_eq!(c.provider, "agent-a");
        assert_eq!(c.consumer, "agent-b");
        assert_eq!(c.status, ContractStatus::Proposed);
        assert!(c.id.is_none());
    }

    #[test]
    fn test_offer_accept_flow() {
        let mut neg = ContractNegotiation::new();
        let c = Contract::new("provider", "consumer", sample_terms());
        let oid = neg.offer(c);
        let accepted = neg.accept(&oid).unwrap();
        assert_eq!(accepted.status, ContractStatus::Active);
        assert!(accepted.id.is_some());
    }

    #[test]
    fn test_offer_reject_flow() {
        let mut neg = ContractNegotiation::new();
        let c = Contract::new("provider", "consumer", sample_terms());
        let oid = neg.offer(c);
        let rejected = neg.reject(&oid, "too expensive");
        assert!(rejected.is_some());
        assert!(neg.accept(&oid).is_none(), "already removed");
    }

    #[test]
    fn test_offer_counter_accept_flow() {
        let mut neg = ContractNegotiation::new();
        let c = Contract::new("provider", "consumer", sample_terms());
        let oid1 = neg.offer(c);
        let mut modified = sample_terms();
        modified.quality_threshold = 0.9;
        let oid2 = neg.counter(&oid1, modified);
        let accepted = neg.accept(&oid2).unwrap();
        assert!((accepted.terms.quality_threshold - 0.9).abs() < f64::EPSILON);
    }

    #[test]
    fn test_register_and_retrieve() {
        let mut reg = ContractRegistry::new();
        let c = Contract::new("a", "b", sample_terms());
        let cid = reg.register(c);
        let found = reg.get(&cid).unwrap();
        assert_eq!(found.provider, "a");
    }

    #[test]
    fn test_active_for_returns_relevant() {
        let mut reg = ContractRegistry::new();
        reg.register(Contract::new("alice", "bob", sample_terms()));
        reg.register(Contract::new("carol", "bob", sample_terms()));
        reg.register(Contract::new("carol", "dave", sample_terms()));

        let bob_active = reg.active_for("bob");
        assert_eq!(bob_active.len(), 2);

        let carol_active = reg.active_for("carol");
        assert_eq!(carol_active.len(), 2);

        let dave_active = reg.active_for("dave");
        assert_eq!(dave_active.len(), 1);

        assert!(reg.active_for("eve").is_empty());
    }

    #[test]
    fn test_verify_passes_when_output_matches() {
        let c = Contract::new("a", "b", sample_terms());
        let result = verify(&c, "processed result");
        assert!(result.passes);
        assert!(result.issues.is_empty());
    }

    #[test]
    fn test_verify_fails_when_no_match() {
        let c = Contract::new("a", "b", sample_terms());
        let result = verify(&c, "something completely different");
        assert!(!result.passes);
        assert!(!result.issues.is_empty());
    }

    #[test]
    fn test_verify_scores_against_threshold() {
        let terms = ContractTerms {
            output_spec: "line1\nline2\nline3".to_string(),
            quality_threshold: 0.6,
            ..sample_terms()
        };
        let c = Contract::new("a", "b", terms);
        // 2 of 3 patterns matched → score 0.667, passes threshold 0.6
        let result = verify(&c, "line1 and line2 are here");
        assert!(result.passes);
        assert!(result.score > 0.6);
    }

    #[test]
    fn test_check_expired() {
        let mut reg = ContractRegistry::new();
        let cid = reg.register(Contract::new("a", "b", sample_terms_with_deadline(5000)));
        let expired = reg.check_expired(10000);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0], cid);
        assert_eq!(reg.get(&cid).unwrap().status, ContractStatus::Expired);
    }

    #[test]
    fn test_contract_status_transitions() {
        let mut reg = ContractRegistry::new();
        let cid = reg.register(Contract::new("a", "b", sample_terms()));
        assert_eq!(reg.get(&cid).unwrap().status, ContractStatus::Active);

        reg.get_mut(&cid).unwrap().status = ContractStatus::Fulfilled;
        assert_eq!(reg.get(&cid).unwrap().status, ContractStatus::Fulfilled);

        reg.get_mut(&cid).unwrap().status = ContractStatus::Breached;
        assert_eq!(reg.get(&cid).unwrap().status, ContractStatus::Breached);
    }

    #[test]
    fn test_multiple_contracts_same_agent() {
        let mut reg = ContractRegistry::new();
        reg.register(Contract::new("alice", "bob", sample_terms()));
        reg.register(Contract::new("alice", "carol", sample_terms()));
        reg.register(Contract::new("alice", "dave", sample_terms()));

        let alice = reg.active_for("alice");
        assert_eq!(alice.len(), 3);
    }

    #[test]
    fn test_describe_offer_keeps_provenance() {
        let mut neg = ContractNegotiation::new();
        let id = neg.offer(Contract::new("alice", "bob", sample_terms()));
        let desc = neg.describe_offer(&id).expect("offer is pending");
        assert!(desc.contains(&id.0));
        assert!(desc.contains("provider"));
    }
}
