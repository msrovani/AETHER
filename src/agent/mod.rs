//! AETHER Agent — o organismo agêntico que costura os especialistas do motor.
//!
//! # O que este módulo é
//!
//! Uma camada **`T2`** (fora do hot path) que transforma as capacidades já
//! existentes do AETHER em um agente com cinco propriedades explícitas:
//!
//! | Premissa | Como aparece aqui |
//! |---|---|
//! | **Inferência** | FHRR (transplante), `LogicPipeline` (SAT), solver Ising (QUBO), memória de fase |
//! | **Agêntica** | laço perceive → roteia → infere → coere → age → observa, com orçamento de passos |
//! | **MoE** | `MoERouter`: gate por competência + confiabilidade aprendida (EXP3), top-k especialistas |
//! | **Coerência** | `CoherenceEngine`: claims tipados, contradição, certificado e abstenção |
//! | **Autoaprendizado** | EXP3 por feedback verificado, imprint de fase e novos fatos no FHRR |
//!
//! # O que ele **não** é
//!
//! * Não é um LLM: não tokeniza, não usa atenção, não faz backpropagation.
//! * Não “sabe” a resposta por magia: cada claim carrega fonte, autoridade e
//!   confiança; sem suporte, a ação é [`Action::Abstain`].
//! * Não aprende sozinho com a própria saída: o reward vem de
//!   [`Feedback::correct`] (rótulo/verificação externa). Auto-elogio não conta.
//!
//! # Fluxo
//!
//! ```text
//! Task ──features──► Router ──top-k──► Experts ──claims+cert──► Coherence
//!   ▲                                                            │
//!   │                                                            ▼
//!   └──────────── Feedback (correct?) ◄── Action (act/cite/propose/abstain)
//!                         │
//!                         ├─ EXP3 atualiza pesos do gate
//!                         ├─ FHRR aprende fato verificado
//!                         └─ política persiste (JSON)
//! ```

pub mod a8_v1;
pub mod abd;
pub mod abstract_backtrack;
pub mod answer_contract;
pub mod ar;
pub mod arith;
pub mod backbone;
pub mod backend;
pub mod bus;
pub mod byte_flow;
pub mod byte_phase;
pub mod cancel;
pub mod cli;
pub mod clip;
pub mod coherence;
pub mod consolidation;
pub mod continuous_loop;
pub mod dec_status;
pub mod dec_upgrade;
pub mod degradation;
pub mod edge_gate;
pub mod embed;
pub mod embed_sidecar;
pub mod embodied;
pub mod epistemic_budget;

pub mod eval;
pub mod executor;
pub mod experts;
pub mod gemma_scribe;
pub mod graph;
pub mod haptic;
pub mod hier_moe;
pub mod hitl;
pub mod hitl_queue;
pub mod identity;
/// JEPA donor + good-view protocol (research; feature `jepa_donor`).
#[cfg(feature = "jepa_donor")]
pub mod jepa;
pub mod junction;
pub mod language;
pub mod latent_reason;
pub mod latent_world;
pub mod law_distill;
pub mod law_pruning;
pub mod learner;
pub mod llm;

/// Infra compartilhada das portas de modalidade (T11).
pub mod modality;

pub mod linucb;
pub mod task_parser;

/// Cliente MCP real (JSON-RPC sobre stdio) — feature `mcp` (fora do default).
#[cfg(feature = "mcp")]
pub mod mcp_client;

pub mod nl_out;
pub mod ocr;
pub mod p2p;
pub mod planner;
pub mod plh;
pub mod policy;
pub mod predict;
pub mod provenance;
pub mod registry;
pub mod research_evidence;
pub mod retraction;
pub mod risk_policy;
pub mod robot;
pub mod router;
pub mod scorecard;
pub mod self_model;
pub mod semantic;
pub mod sensor;
pub mod sleep_cycle;
pub mod speech;
pub mod tab;
pub mod telemetry;
pub mod tnl_in;
pub mod tool;
pub mod tool_agent;
pub mod tools;
pub mod undo_sgdb;
pub mod vertical;
pub mod vision;
pub mod working;

use std::path::PathBuf;

use crate::core::certificate::{Certificate as EngineCertificate, Provenance};
use crate::core::knowledge_bridge_f1::{Certificate as BridgeCertificate, ScopeId};
use crate::json::Json;

use self::coherence::{CoherenceEngine, CoherenceResult};
use self::consolidation::Episode as ConsolidationEpisode;
use self::experts::{default_experts, Expert};
pub use self::experts::{MemoryCitations, RecallCitation};
use self::policy::PolicyMemory;
use self::router::MoERouter;
use self::sleep_cycle::{SleepConfig, SleepCycle, SleepReport};
use self::working::WorkingMemory;
use crate::core::self_field::{SelfField, SelfFrame};

pub use a8_v1::{
    a8_v1_flag, criteria as a8_v1_criteria, enter_v1_allowed, enter_v1_default, hitl_sanction_255,
    write_criteria_artifact as write_a8_v1_criteria, A8V1Criterion, A8_V1_CRITERIA_PATH,
};
pub use abd::{
    ladder_is_consistent, observed_claim, probe_action, probe_certificate, sanitize_probe_claim,
    AbdDecision, AbdReason, AbdSession, ProbeRequest, ABD_MAX_PROBES_PER_TURN, ABD_PROBE_AUTH_CAP,
};
pub use abstract_backtrack::{
    majority_link, Abstraction, InvState, JointOutcome, JointUnknown, LinearInvariant, Reconstruct,
    ReconstructMode, VariableKey, VerticalDecision, VerticalSession, JOINT_NODE_CAP,
    MAX_ABSTRACTIONS,
};
pub use answer_contract::{
    reconstruct as reconstruct_claim, AnswerContract, Eps, ReconstructClaim, ValueKind,
};
pub use backbone::{probe_never_acts, CognitiveBackbone, Episode, MorphInput, T_MOE_EXPERTS_CAP};
pub use bus::{promote_key_255, run_trio_turn, TrioOpts, TrioTurn, LEARN_AUTH_CAP};
pub use cancel::{CancelReason, CancelToken};
pub use consolidation::{
    ConsolidationReport, ConsolidationWorker, EpisodeSource, FixtureEpisodeSource,
    SgdbEpisodeSource,
};
pub use dec_status::DecTomadaStatus;
pub use dec_upgrade::{
    abort_rollback, active_model_paths, apply_smoke_result, begin_upgrade, cutover_promote,
    detail_block, engine_label_from_ids, hw_compat_for, load_active_lock, load_catalog,
    mark_download_approved, revert_previous, CatalogReader, DecLamps, DecSlot, DecUpgradePhase,
    DecUpgradeState, LampColor, ACTIVE_LOCK, CATALOG_PATH, STATE_PATH as DEC_UPGRADE_STATE_PATH,
};
pub use degradation::{
    DegradationLatch, DegradationSignal, Mode as DegradationMode, DEGRADATION_STRIKES,
};
pub use embed::{EmbedBank, EmbedEra, EmbedPort, EmbedVector};
pub use eval::{default_eval_path, EvalReport, EvalTier};
pub use executor::ToolExecutor;
pub use gemma_scribe::{
    active_scribe_path, ensure_scribe_fields_on_active_lock, scribe_opt_in, scribe_runtime_policy,
    vram_free_from_host_report, GemmaScribePort, ScribeRuntime, DEFAULT_AND_PEAK_MB, ENV_SCRIBE,
};
pub use hier_moe::{
    best_passing, measure, rerank, sweep, top_k_lsh_into, DirectionMeasure, HierMoeStatus,
    LshConfig, PathMeasure, Round, DEFAULT_ROUND, HIER_MOE_STATUS_PATH, RERANK_TOP, REV_ROUND,
};
pub use hitl::{apply_hitl, HitlDecision, HitlKind, HitlRequest};
pub use hitl_queue::{
    append_decision, enqueue as hitl_enqueue, enqueue_promote,
    load_decisions as hitl_load_decisions, load_pending as hitl_load_pending,
    load_unresolved as hitl_load_unresolved, queue_exists, rewrite_queue_without,
    HITL_DECISIONS_PATH, HITL_QUEUE_PATH,
};
pub use identity::{chain_digest, claim_digest, group_digest, ClaimIndex};
pub use junction::{min_sum_ve, Table, VeOutcome};
pub use language::{
    adapt_text, GoalSchema, LanguageCaps, LanguageError, LanguageParseTool, LanguagePort,
    ParserPort, Style, Style as LanguageStyle,
};
pub use law_distill::{
    distill, fit_law, fit_law_point_residuals, DistillDecision, DistilledLaw, ExistingLaw,
};
pub use law_pruning::{
    discover_invariants, discover_permutation, invariant_verified_on,
    invariant_verified_on_counted, measure_curriculum, measure_curriculum_arms,
    measure_curriculum_yoked, measure_family, measure_invariant_arms, measure_invariants,
    measure_transfer, measure_transfer_with_support, search_nodes, variable_signatures,
    CurriculumArms, CurriculumCurve, CurriculumReport, InvariantArm, InvariantArms,
    InvariantReport, LawLibrary, LawStat, ObserveCost, PruneReport, TransferReport, VerifyCost,
    LAW_NODE_CAP, LAW_SUPPORT_MIN, LAW_SUPPORT_MIN_CONSERVATIVE,
};
pub use learner::{EpisodeRecord, Learner};
pub use linucb::{
    goal_features, linucb_enabled, linucb_enabled_with, ContextualTools, LinUcb, LINUCB_DIM,
    LINUCB_POLICY_KEY,
};
pub use nl_out::{
    certify_utterance, certify_utterance_template, judge_claim_text, CertifiedUtterance,
};
pub use ocr::{DocRef, OcrPort, OcrResult};
pub use planner::{PlanStep, Planner};
pub use predict::PredictExpert;
pub use predict::{
    forecast_series, metacog_should_abstain, parse_series_query, PredictReport, NRMSE_OOD,
    PREDICT_AUTH_CAP, WASHOUT_MIN,
};
pub use provenance::{
    corroborate, corroborated_claim, AuditTrace, Corroboration, Witness, MIN_INDEPENDENT_CHAINS,
};
pub use registry::ToolRegistry;
pub use retraction::{Retraction, RetractionEntry, RetractionLedger};
pub use risk_policy::{
    agent_kill_switch, class_for_tool, gate_before_call, gate_before_call_with, goal_hitl_token,
    hitl_medium_required, hitl_medium_required_with, hitl_token_ok, matrix_json, requirement_for,
    write_matrix_artifact, HitlRequirement, RiskRow, HITL_MEDIUM_POLICY_KEY, RISK_MATRIX,
};
pub use scorecard::{
    default_scorecard_path, load_suite, parse_goal_spec, run_suite, AcquisitionMetrics,
    AgentScorecard, SuiteCase, T0Metrics, TierLine, SCORECARD_SCHEMA,
};
pub use self_model::SelfModel;
pub use speech::{SttPort, SttResult, TtsPort, TtsResult};
pub use tab::{
    claims_from_tab, facts_jsonl, parse_tabular, parse_tabular_with, write_facts, TabDoc, TabError,
    TabMapping, TabRole, TabSchema, TabTool, TAB_AUTH,
};
pub use telemetry::{goal_label, EpisodeTrace, StepTrace};
pub use tnl_in::{
    gate_fixtures as tnl_in_gate_fixtures, tnl_in_contract_json, write_tnl_in_contract,
    TNL_IN_CONTRACT_PATH, TNL_IN_CONTRACT_VERSION,
};
pub use tool::{
    Budget, Cost, Effect, Goal, GoalKind, Risk, Snapshot, SuccessCriteria, Tool, ToolContext,
    ToolError, ToolOutcome, ToolSchema, UndoBackend, UndoOp, VerifiedFact, WorldState,
    AUTHORITY_CORROBORATED, AUTHORITY_HITL, AUTHORITY_QUARANTINE, AUTHORITY_VERIFIED,
};
pub use tool_agent::{GoalOutcome, ToolAgent, VerifyTool};
pub use tools::{
    claims_from_research_json, code_generate_mode, code_lm_caps, coder_t3_generator_declared,
    default_coder_t3_path, extract_json_object, grammar_parse_rate, is_research_persist_goal,
    parse_constrained, pass_at_k, rasp_resolve_anchor, research_network_enabled,
    research_persist_authority, resolve_sandbox_path, run_coder_t3, shell_kill_switch, shell_mode,
    CodeApplyProposalTool, CodeAstGrepTool, CodeCheckTool, CodeEvalTool, CodeGenMode,
    CodeGenerateTool, CodeGrammarTool, CodeLmCaps, CodeLmTool, CodeLoopTool, CodePatchTool,
    CodeTestTool, CoderT3Report, FsReadTool, FsWriteTool, GoalProposeTool, HttpGetTool,
    McpCallTool, MemoryWriteTool, PatchOp, PatchProposal, PredictSeriesTool, ResearchExpandTool,
    ResearchQueryTool, ShellMode, ShellTool, CODER_T3_PILOT, CODE_AUTH_CAP, RESEARCH_AUTH_CAP,
    SHELL_AUTH_CAP,
};
pub use undo_sgdb::SgdbUndoBackend;
pub use vertical::{
    ascend_guarded, compression_residual, law_phase_vector, transfer_law, Ascent,
    SpecialistRegistry, MAX_RESIDUAL, MAX_SPECIALISTS, SPECIALIST_DIM,
};
pub use vision::{VisionObs, VisionPort, VISION_AUTH_CAP};

/// Identidade estável de um especialista (1 byte para logs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpertId {
    /// Fatos relacionais via FHRR (transplante).
    Transplant,
    /// Memória associativa de fase.
    Phase,
    /// SAT/3-CNF via `LogicPipeline`.
    Logic,
    /// QUBO/Ising via solver termodinâmico.
    Solver,
    /// Memória durável (SGDB).
    Memory,
    /// Séries / mundo preditivo (A8 / P5).
    Predict,
}

impl ExpertId {
    /// Código estável.
    pub const fn code(self) -> u8 {
        match self {
            Self::Transplant => 0,
            Self::Phase => 1,
            Self::Logic => 2,
            Self::Solver => 3,
            Self::Memory => 4,
            Self::Predict => 5,
        }
    }

    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Transplant => "transplant",
            Self::Phase => "phase",
            Self::Logic => "logic",
            Self::Solver => "solver",
            Self::Memory => "memory",
            Self::Predict => "predict",
        }
    }

    /// Custo relativo esperado (roteador penaliza).
    pub const fn cost(self) -> f32 {
        match self {
            Self::Transplant => 0.2,
            Self::Phase => 0.3,
            Self::Logic => 1.0,
            Self::Solver => 1.2,
            Self::Memory => 0.8,
            Self::Predict => 0.6,
        }
    }
}

/// Tarefa estruturada. Texto só existe na borda; o motor vê vetores.
#[derive(Clone, Debug)]
pub enum Task {
    /// Consulta relacional: `subject ⊗ relation → value`.
    Fact {
        /// Entidade.
        subject: String,
        /// Relação.
        relation: String,
    },
    /// Completar padrão de fase a partir de uma pista.
    Recall {
        /// Pista em fases (`D`).
        cue: Vec<f32>,
    },
    /// Satisfazer 3-CNF.
    Satisfy {
        /// Variáveis.
        n: usize,
        /// Cláusulas.
        clauses: Vec<crate::core::logic_pipeline::Clause3>,
    },
    /// Minimizar QUBO `−½ sᵀJs − hᵀs`.
    Optimize {
        /// Dimensão.
        n: usize,
        /// Matriz `n×n` row-major.
        j: Vec<f64>,
        /// Campo `h`.
        h: Vec<f64>,
    },
    /// Consulta textual durável (SGDB).
    Memory {
        /// Consulta.
        query: String,
        /// Escopo do organismo autenticado (null-scoping explícito).
        scope: ScopeId,
        /// Hits já recuperados fora do lock do agente (UB-01).
        /// `None` = o especialista consulta o próprio cliente.
        preloaded: Option<Vec<crate::knowledge::sgdb::TextHit>>,
    },
    /// Previsão de série tipada (T-PRED / A8) — sem bytes crus.
    Predict {
        /// Amostras da série.
        series: Vec<f32>,
        /// Horizonte (1..=5).
        horizon: usize,
    },
    /// Problema matemático simbólico: "x + 3 = 7", "elevado a 2", etc.
    Math {
        /// Expressão matemática em notação infixa simples.
        expression: String,
    },
    /// Classificação de sentimento/padrão: "positivo/negativo", "alto/baixo", etc.
    Classification {
        /// Features de entrada (vetor fixo de f32).
        features: Vec<f32>,
        /// Rótulos possíveis (sem tokenização; labels são strings fixas).
        labels: Vec<String>,
    },
    /// Geração determinística de sequência de fases (modo sem token).
    Generation {
        /// Padrão inicial em fases (cue).
        cue: Vec<f32>,
        /// Máximo comprimento da sequência a gerar.
        max_len: usize,
    },
}

impl Task {
    /// Tipo grosseiro (para features e logging).
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Fact { .. } => "fact",
            Self::Recall { .. } => "recall",
            Self::Satisfy { .. } => "satisfy",
            Self::Optimize { .. } => "optimize",
            Self::Memory { .. } => "memory",
            Self::Predict { .. } => "predict",
            Self::Math { .. } => "math",
            Self::Classification { .. } => "classification",
            Self::Generation { .. } => "generation",
        }
    }
}

/// Features contínuas da tarefa (entrada do gate MoE).
#[derive(Clone, Copy, Debug, Default)]
pub struct TaskFeatures {
    /// `1.0` para o tipo correspondente.
    pub fact: f32,
    /// Tipo recall.
    pub recall: f32,
    /// Tipo SAT.
    pub satisfy: f32,
    /// Tipo QUBO.
    pub optimize: f32,
    /// Tipo memória.
    pub memory: f32,
    /// Tipo previsão (T-PRED).
    pub predict: f32,
    /// Dimensão normalizada (`log2(n+1)/8`).
    pub dims: f32,
    /// Densidade de restrições (`m/(n²)`, saturada).
    pub density: f32,
}

impl TaskFeatures {
    /// Extrai features da tarefa.
    pub fn from_task(task: &Task) -> Self {
        let mut f = Self::default();
        match task {
            Task::Fact { .. } => f.fact = 1.0,
            Task::Recall { cue } => {
                f.recall = 1.0;
                f.dims = ((cue.len().max(1) as f32).log2() / 8.0).min(1.0);
            }
            Task::Satisfy { n, clauses } => {
                f.satisfy = 1.0;
                f.dims = ((*n as f32 + 1.0).log2() / 8.0).min(1.0);
                f.density = (clauses.len() as f32 / (*n as f32 * *n as f32).max(1.0)).min(1.0);
            }
            Task::Optimize { n, .. } => {
                f.optimize = 1.0;
                f.dims = ((*n as f32 + 1.0).log2() / 8.0).min(1.0);
            }
            Task::Memory { .. } => f.memory = 1.0,
            Task::Predict { series, .. } => {
                f.predict = 1.0;
                f.dims = ((series.len().max(1) as f32).log2() / 8.0).min(1.0);
            }
            Task::Math { .. } => {
                f.optimize = 1.0; // reutilizar optimize flag para math
                f.dims = 0.5; // math tem dimensão média
            }
            Task::Classification { .. } => {
                f.memory = 1.0; // classification usa memory expertise
                f.dims = 0.3;
            }
            Task::Generation { .. } => {
                f.predict = 1.0;
                f.dims = 0.7;
            }
        }
        f
    }
}

/// Afirmação tipada — a unidade de evidência do agente.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    /// Sujeito (entidade).
    pub subject: String,
    /// Relação.
    pub relation: String,
    /// Valor/objeto.
    pub value: String,
    /// Confiança do especialista (`0..=1`).
    pub confidence: f32,
    /// Autoridade social (`0..=255`).
    pub authority: u8,
    /// Especialista de origem.
    pub source: ExpertId,
    /// Proveniência.
    pub provenance: Provenance,
}

impl Claim {
    /// Constrói uma claim com autoridade de default do especialista.
    pub fn new(
        subject: impl Into<String>,
        relation: impl Into<String>,
        value: impl Into<String>,
        confidence: f32,
        authority: u8,
        source: ExpertId,
        provenance: Provenance,
    ) -> Self {
        Self {
            subject: subject.into(),
            relation: relation.into(),
            value: value.into(),
            confidence: confidence.clamp(0.0, 1.0),
            authority,
            source,
            provenance,
        }
    }

    /// Chave de grupo (sujeito + relação, normalizados).
    pub fn group(&self) -> (String, String) {
        (
            self.subject.trim().to_lowercase(),
            self.relation.trim().to_lowercase(),
        )
    }

    /// Comparação de valor tolerante a caixa/espaço.
    pub fn same_value(&self, other: &Self) -> bool {
        self.value.trim().eq_ignore_ascii_case(other.value.trim())
    }
}

/// Saída de um especialista.
#[derive(Clone, Debug)]
pub struct ExpertOutput {
    /// Especialista.
    pub expert: ExpertId,
    /// Afirmações.
    pub claims: Vec<Claim>,
    /// Confiança global (`0..=1`).
    pub confidence: f32,
    /// Certificado físico (quando existe: solver/lógica).
    pub certificate: Option<EngineCertificate>,
    /// Detalhe legível (diagnóstico, não prompt).
    pub detail: String,
    /// Custo medido em µs.
    pub cost_us: u64,
}

impl ExpertOutput {
    /// Saída vazia/abstida de um especialista.
    pub fn empty(expert: ExpertId, detail: impl Into<String>) -> Self {
        Self {
            expert,
            claims: Vec::new(),
            confidence: 0.0,
            certificate: None,
            detail: detail.into(),
            cost_us: 0,
        }
    }
}

/// Feedback verificado (externo ao agente).
#[derive(Clone, Debug, Default)]
pub struct Feedback {
    /// O resultado estava correto? (`None` = só feedback intrínseco).
    pub correct: Option<bool>,
    /// Valor esperado (permite aprender um fato novo).
    pub expected: Option<Claim>,
}

/// Ação prescrita pela matriz 2D.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Age e cita.
    Act,
    /// Cita, mas não age (autoridade alta + ambíguo/contestado).
    Cite,
    /// Propõe (coerente sem fonte forte).
    Propose,
    /// Abstem-se.
    Abstain,
}

impl Action {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Act => "act",
            Self::Cite => "cite",
            Self::Propose => "propose",
            Self::Abstain => "abstain",
        }
    }
}

/// Resultado completo de uma execução do agente.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// Tarefa.
    pub task: Task,
    /// Saídas dos especialistas consultados (ordem de execução).
    pub outputs: Vec<ExpertOutput>,
    /// Coerência final.
    pub coherence: CoherenceResult,
    /// Especialistas executados.
    pub experts_used: Vec<ExpertId>,
    /// Passos do laço.
    pub steps: usize,
    /// Ação final.
    pub action: Action,
    /// Resposta principal (se houver).
    pub answer: Option<Claim>,
    /// Vizinho mais próximo da memória de trabalho: `(índice, alinhamento)`.
    pub working_hit: Option<(usize, f32)>,
}

/// Configuração do agente.
#[derive(Clone, Debug)]
pub struct AgentConfig {
    /// Especialistas por passo (mínimo 1).
    pub top_k: usize,
    /// Passos máximos do laço agêntico.
    pub max_steps: usize,
    /// Confiança mínima para agir sem mais evidência.
    pub min_confidence: f32,
    /// Semente determinística do roteador.
    pub seed: u64,
    /// Dimensão do FHRR do transplante.
    pub dim: usize,
    /// Traços do FHRR (superposição redundante).
    pub traces: usize,
    /// Caminho do JSONL de fatos (`data/facts.jsonl` por default).
    pub facts_path: PathBuf,
    /// Política persistida (pesos EXP3). `None` = só memória.
    pub policy_path: Option<PathBuf>,
    /// Especificação do SGDB para o especialista de memória (`None` = desligado).
    pub sgdb: Option<String>,
    /// Política do self-model das tools (P1). `None` = só memória.
    pub tool_policy_path: Option<PathBuf>,
    /// Escopo das tools.
    pub scope: ScopeId,
    /// Política de mundo (A4 / G-A4).
    pub world: WorldPolicy,
    /// Política do ciclo de consolidação em ócio.
    pub sleep: SleepConfig,
    /// Política operacional carregada (probe budget, sono). Flags de kill
    /// switch continuam em ambiente.
    pub policy: Option<PolicyMemory>,
    /// Codebook semântico do PLH (JSON). `None` = codebook aleatório.
    pub plh_codebook_path: Option<PathBuf>,
    /// Caminho do doador JEPA (feature `jepa_donor`). `None` = desligado.
    pub jepa_donor_path: Option<PathBuf>,
}

/// Política de acesso ao mundo (sandbox / HTTP / MCP). Deny-default.
#[derive(Clone, Debug)]
pub struct WorldPolicy {
    /// Raiz da sandbox de `fs.*` (caminhos resolvidos sob esta raiz).
    pub sandbox_root: PathBuf,
    /// Hosts permitidos em `http.get` (lowercase, sem porta).
    pub http_hosts: Vec<String>,
    /// Se `false`, `http.get` valida allowlist mas **não** abre socket.
    pub http_fetch: bool,
    /// Nomes MCP tipados permitidos em `mcp.call`.
    pub mcp_allow: Vec<String>,
}

impl Default for WorldPolicy {
    fn default() -> Self {
        Self {
            sandbox_root: PathBuf::from("target/aether_sandbox"),
            http_hosts: Vec::new(),
            http_fetch: false,
            mcp_allow: vec![
                "memory.recall".into(),
                "memory.write".into(),
                "sgdb.context".into(),
            ],
        }
    }
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            top_k: 2,
            max_steps: 2,
            min_confidence: 0.75,
            seed: 0xA37E_1A9E,
            dim: 1024,
            traces: 8,
            facts_path: PathBuf::from("data/facts.jsonl"),
            policy_path: None,
            sgdb: None,
            tool_policy_path: None,
            scope: ScopeId::new(1, 0, 1),
            world: WorldPolicy::default(),
            sleep: SleepConfig::default(),
            policy: None,
            plh_codebook_path: None,
            jepa_donor_path: None,
        }
    }
}

/// Telemetria do agente.
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentMetrics {
    /// Execuções.
    pub runs: u64,
    /// Passos totais.
    pub steps: u64,
    /// Ações `Act`.
    pub acts: u64,
    /// Abstenções.
    pub abstentions: u64,
    /// Feedback correto.
    pub correct: u64,
    /// Feedback incorreto.
    pub wrong: u64,
}

/// Teto do buffer de episódios do agente (drenado pelo worker).
const EPISODE_CAP: usize = 64;

/// Novidade (`z-score`) a partir da qual vale abrir sonda abdutiva.
pub const PROBE_NOVELTY_Z: f32 = 2.5;
/// Suporte de recall abaixo do qual vale abrir sonda mesmo sem novidade.
pub const PROBE_SUPPORT_FLOOR: f32 = 0.30;

/// Decide se a abstenção deve virar sonda (`B10`).
///
/// No warm-up do `SelfField` mantém o comportamento anterior (`true`); depois
/// só sonda quando a novidade interna é alta **ou** o suporte de recall é baixo.
/// É uma política de custo, não de autoridade: a sonda continua com teto 120.
pub fn should_probe(self_field_ready: bool, novelty_z: f32, support: f32) -> bool {
    if !self_field_ready {
        return true;
    }
    (novelty_z.is_finite() && novelty_z > PROBE_NOVELTY_Z) || support < PROBE_SUPPORT_FLOOR
}

/// Agente AETHER.
pub struct AetherAgent {
    experts: Vec<Box<dyn Expert>>,
    router: MoERouter,
    coherence: CoherenceEngine,
    cfg: AgentConfig,
    metrics: AgentMetrics,
    /// F1/G-ABD: sessão de sondagem do turno corrente.
    abd: AbdSession,
    /// Latch monotônico de degradação (fail-closed na atuação).
    degradation: DegradationLatch,
    /// Campo metacognitivo de 16 canais (persistente entre requests).
    self_field: SelfField,
    /// Cache associativo de trabalho (S-Hop, `D=160`).
    working: WorkingMemory,
    /// Episódios contínuos observados (buffer limitado; drenado pelo worker).
    episodes: Vec<ConsolidationEpisode>,
    /// Ciclo de consolidação em ócio.
    sleep: SleepCycle,
    /// Doador JEPA (feature `jepa_donor`). Vetores determinísticos na borda.
    #[cfg(feature = "jepa_donor")]
    donor: Option<crate::agent::jepa::HashDonor>,
}

impl std::fmt::Debug for AetherAgent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AetherAgent")
            .field("experts", &self.experts.len())
            .field("config", &self.cfg)
            .field("metrics", &self.metrics)
            .finish()
    }
}

impl AetherAgent {
    /// Cria o agente com os especialistas padrão.
    pub fn new(cfg: AgentConfig) -> Self {
        let experts = default_experts(&cfg);
        let mut router = MoERouter::new(cfg.seed, cfg.policy_path.clone());
        router.load();
        let sleep_cfg = match &cfg.policy {
            Some(p) => SleepConfig::from_policy(cfg.sleep, p),
            None => cfg.sleep,
        };
        let sleep = SleepCycle::new(sleep_cfg);
        let mut abd = AbdSession::new();
        if let Some(p) = &cfg.policy {
            abd.set_budget(p.effective_u64(
                "abd.probe_budget",
                None,
                crate::agent::epistemic_budget::TOOL_PROBE_BUDGET_DEFAULT,
            ));
        }
        #[cfg(feature = "jepa_donor")]
        let donor = if cfg.jepa_donor_path.is_some() {
            // Stub determinístico na borda; hash sem tokenização nem gradiente.
            Some(crate::agent::jepa::HashDonor::new(
                crate::agent::embed::EmbedEra::bge_m3_1024(),
            ))
        } else {
            None
        };
        Self {
            experts,
            router,
            coherence: CoherenceEngine::default(),
            cfg,
            metrics: AgentMetrics::default(),
            abd,
            degradation: DegradationLatch::new(),
            self_field: SelfField::new(),
            working: WorkingMemory::default(),
            episodes: Vec::new(),
            sleep,
            #[cfg(feature = "jepa_donor")]
            donor,
        }
    }

    /// Configuração.
    pub fn config(&self) -> &AgentConfig {
        &self.cfg
    }

    /// Doador JEPA determinístico na borda (feature `jepa_donor`).
    #[cfg(feature = "jepa_donor")]
    pub fn donor(&self) -> Option<&crate::agent::jepa::HashDonor> {
        self.donor.as_ref()
    }

    /// Métricas.
    pub fn metrics(&self) -> AgentMetrics {
        self.metrics
    }

    /// Pesos atuais do gate (ordem dos especialistas).
    pub fn router_weights(&self) -> Vec<f32> {
        self.router.weights()
    }

    /// Especialistas registrados.
    pub fn experts(&self) -> Vec<(ExpertId, f32)> {
        self.experts
            .iter()
            .map(|e| (e.id(), self.router.weight_of(e.id())))
            .collect()
    }

    /// Passos observados pelo `SelfField`.
    pub fn self_field_steps(&self) -> u64 {
        self.self_field.steps()
    }

    /// Abstenções declaradas pelo `SelfField`.
    pub fn self_field_abstained(&self) -> u64 {
        self.self_field.abstained()
    }

    /// Erro corrente de auto-predição do `SelfField`.
    pub fn self_field_error(&self) -> f32 {
        self.self_field.self_prediction_error()
    }

    /// O `SelfField` já passou do warm-up?
    pub fn self_field_ready(&self) -> bool {
        self.self_field.steps() >= u64::from(self.self_field.config().warmup_steps)
    }

    /// Z-score de novidade do `SelfField`.
    pub fn self_field_novelty(&self) -> f32 {
        self.self_field.novelty_z()
    }

    /// Drena os episódios contínuos observados.
    pub fn take_episodes(&mut self) -> Vec<ConsolidationEpisode> {
        std::mem::take(&mut self.episodes)
    }

    /// Entradas da memória de trabalho.
    pub fn working_len(&self) -> usize {
        self.working.len()
    }

    /// Semeia uma chave consolidada no cache de trabalho (`authority <= 120`).
    pub fn seed_working(
        &mut self,
        key: [f32; crate::quasi_qi::m5_dense::SHOP_DIM],
        label: &str,
        support: f32,
    ) -> usize {
        self.working.insert(key, label, support)
    }

    /// Limpa o cache de trabalho.
    pub fn reset_working(&mut self) {
        self.working = WorkingMemory::default();
    }

    /// Rótulo de uma entrada do cache de trabalho.
    pub fn working_label(&self, idx: usize) -> Option<&str> {
        self.working.entry(idx).map(|e| e.label.as_str())
    }

    /// Executa o ciclo de consolidação em ócio (determinístico, `T2`).
    ///
    /// O gatilho é por estado (`free_energy`, episódios pendentes e cooldown em
    /// turnos), nunca por relógio de parede.
    pub fn run_sleep_cycle(&mut self, free_energy: f32) -> SleepReport {
        let turn = self.metrics.runs;
        let mut episodes = std::mem::take(&mut self.episodes);
        let report = self
            .sleep
            .run(free_energy, turn, &mut episodes, &mut self.working);
        // Devolve o que não foi drenado (ciclo bloqueado ou acima do máximo).
        let space = EPISODE_CAP.saturating_sub(self.episodes.len());
        let keep = episodes.len().min(space);
        self.episodes.extend_from_slice(&episodes[..keep]);
        report
    }

    /// Episódios pendentes no buffer.
    pub fn pending_episodes(&self) -> usize {
        self.episodes.len()
    }

    /// Worker do ciclo de sono (leitura para gates).
    pub fn sleep_worker(&self) -> &ConsolidationWorker {
        self.sleep.worker()
    }

    /// Executa o laço agêntico (sem aprender).
    pub fn run(&mut self, task: &Task) -> Outcome {
        self.run_with_cancel(task, &CancelToken::new())
    }

    /// Executa consumindo a tarefa: `Outcome.task` recebe o valor sem clone.
    ///
    /// A borda HTTP usa esta forma (QUBO de 32 KiB não é copiado de novo).
    pub fn run_owned(&mut self, task: Task) -> Outcome {
        self.run_owned_with_cancel(task, &CancelToken::new())
    }

    /// Executa o laço com **ponto de verificação entre passos**.
    ///
    /// O `CancelToken` é consultado a cada iteração (nunca no meio de uma
    /// tool): cancelado, o turno para e nenhum `Act` novo é emitido — o
    /// resultado vira `Abstain`, que é a saída segura e auditável.
    pub fn run_with_cancel(&mut self, task: &Task, cancel: &CancelToken) -> Outcome {
        self.run_owned_with_cancel(task.clone(), cancel)
    }

    fn run_owned_with_cancel(&mut self, task: Task, cancel: &CancelToken) -> Outcome {
        // W3.13: teto SAT/QUBO n≤64 mesmo se a API falhar.
        match &task {
            Task::Satisfy { n, .. } | Task::Optimize { n, .. } if *n == 0 || *n > 64 => {
                self.metrics.runs += 1;
                self.metrics.abstentions += 1;
                let mut last = self.coherence.merge_step(&[]);
                last.action = Action::Abstain;
                last.rationale = format!("n={n} fora de 1..=64");
                return Outcome {
                    task,
                    outputs: Vec::new(),
                    coherence: last,
                    experts_used: Vec::new(),
                    steps: 0,
                    action: Action::Abstain,
                    answer: None,
                    working_hit: None,
                };
            }
            _ => {}
        }
        let features = TaskFeatures::from_task(&task);
        self.abd.reset_turn();
        self.coherence.begin_turn();
        let working_key = working::task_key(&task);
        // Hook de ablação (GI-03/W-27): compilado apenas com `--features ablation-hooks`.
        let shop_off = ablation_off("AETHER_ABL_SHOP");
        let working_hit = if shop_off {
            None
        } else {
            self.working.recall(&working_key)
        };
        let mut outputs: Vec<ExpertOutput> = Vec::new();
        let mut used: Vec<ExpertId> = Vec::new();
        let mut steps = 0usize;
        let mut last = self.coherence.merge_step(&[]);
        let mut cancelled: Option<CancelReason> = None;

        while steps < self.cfg.max_steps.max(1) {
            if let Err(reason) = cancel.check() {
                cancelled = Some(reason);
                break;
            }
            let probes: Vec<f32> = self
                .experts
                .iter()
                .map(|e| e.probe(&task, &features))
                .collect();
            let picks = self.router.select(&probes, self.cfg.top_k, &used);
            if picks.is_empty() {
                break;
            }
            steps += 1;
            let first_new = outputs.len();
            for idx in picks {
                let output = self.experts[idx].infer(&task);
                used.push(output.expert);
                outputs.push(output);
            }
            last = self.coherence.merge_step(&outputs[first_new..]);
            // Para cedo quando a evidência já sustenta agir com confiança.
            if last.action == Action::Act && last.support >= self.cfg.min_confidence {
                break;
            }
            // Metacognição a cada 4 passos (reduz overhead de syscalls/
            // env checks). O `observe` ainda roda a cada passo (apenas dado),
            // mas a decisão de `should_abstain` é a cada 4 passos.
            if steps % 4 == 0 {
                let frame = SelfFrame::new(last.support, 1.0 - last.support, last.consensus, 0.0);
                // Hook de ablação (GI-03/W-27): compilado apenas com `--features ablation-hooks`.
                let self_field_off = ablation_off("AETHER_ABL_SELF_FIELD");
                if last.action == Action::Act
                    && !self_field_off
                    && self.self_field.should_abstain(last.support, frame)
                {
                    last.action = Action::Cite;
                    last.rationale = format!("{} [self-field: novidade]", last.rationale);
                }
                if !self_field_off {
                    let _ = self.self_field.observe(frame, 16.7);
                }
            }
            // Se a ambiguidade é só falta de um segundo parecer, o laço
            // continua; sem candidatos novos, `select` devolve vazio.
        }

        // Cancelamento: interrompe a atuacao, preserva a evidencia ja coletada.
        if let Some(reason) = cancelled {
            if last.action == Action::Act {
                last.action = Action::Abstain;
                last.answer = None;
            }
            last.rationale = format!("{} [cancelado: {}]", last.rationale, reason.label());
        }
        self.metrics.runs += 1;
        self.metrics.steps += steps as u64;
        // W6.1: gap de certificado incoerente observa LowCertificateGap.
        if outputs
            .iter()
            .any(|o| o.certificate.as_ref().is_some_and(|c| !c.is_coherent()))
        {
            let _ = self
                .degradation
                .observe(crate::agent::degradation::DegradationSignal::LowCertificateGap);
        }
        // Supervisor: degradado falha fechado — `Act`/`Propose` viram `Cite`.
        let enforced = self.degradation.gate(last.action);
        if enforced != last.action {
            last.action = enforced;
            if enforced == Action::Abstain {
                last.answer = None;
            }
            last.rationale = format!("{} [latch: atuacao bloqueada]", last.rationale);
        }
        // Metacognição (T2): o campo de 16 canais é consultado antes de aceitar
        // `Act` e aprende com o quadro observado. Ele só veta (nunca promove).
        let frame = SelfFrame::new(last.support, 1.0 - last.support, last.consensus, 0.0);
        // Hook de ablação (GI-03/W-27): compilado apenas com `--features ablation-hooks`.
        let self_field_off = ablation_off("AETHER_ABL_SELF_FIELD");
        if last.action == Action::Act
            && !self_field_off
            && self.self_field.should_abstain(last.support, frame)
        {
            last.action = Action::Cite;
            last.rationale = format!("{} [self-field: novidade]", last.rationale);
        }
        if !self_field_off {
            let _ = self.self_field.observe(frame, 16.7);
        }

        // Episódio contínuo: só tarefas com trajetória real (Predict). O estado
        // vira (x, dx) para o SINDy do worker de consolidação.
        if let Task::Predict { series, .. } = &task {
            if series.len() >= 8 && self.episodes.len() < EPISODE_CAP {
                let trajectory: Vec<[f32; 2]> =
                    series.windows(2).map(|w| [w[0], w[1] - w[0]]).collect();
                self.episodes.push(ConsolidationEpisode {
                    family: 0,
                    series: trajectory,
                    surprise: (1.0 - last.support).clamp(0.0, 1.0),
                    origin_key: Some(working_key),
                });
            }
        }
        // Registra o turno no cache de trabalho (o recall foi do início).
        self.working.insert(working_key, task.kind(), last.support);
        if last.action == Action::Act {
            self.metrics.acts += 1;
        }
        if last.action == Action::Abstain {
            self.metrics.abstentions += 1;
        }
        Outcome {
            task,
            outputs,
            action: last.action,
            answer: last.answer.clone(),
            coherence: last,
            experts_used: used,
            steps,
            working_hit,
        }
    }

    /// Aprende com feedback verificado.
    ///
    /// Sem `correct`, só o sinal **intrínseco** de coerência conta (e o
    /// reward máximo é 0.5, para não confundir “coerente” com “verdadeiro”).
    pub fn learn(&mut self, outcome: &Outcome, feedback: &Feedback) {
        let reward = match feedback.correct {
            Some(true) => {
                self.metrics.correct += 1;
                1.0
            }
            Some(false) => {
                self.metrics.wrong += 1;
                0.0
            }
            None => {
                if outcome.coherence.action == Action::Abstain {
                    0.0
                } else {
                    0.5 * outcome.coherence.support
                }
            }
        };
        self.router.update(&outcome.experts_used, reward);
        for expert in self.experts.iter_mut() {
            expert.learn(&outcome.task, feedback);
        }
        self.router.persist();
    }

    /// Atalho: consulta um fato e devolve o resultado.
    pub fn ask_fact(&mut self, subject: &str, relation: &str) -> Outcome {
        self.run(&Task::Fact {
            subject: subject.to_string(),
            relation: relation.to_string(),
        })
    }

    /// F1/G-ABD: transforma a última abstenção em **uma** sonda limitada.
    ///
    /// Só age quando a decisão foi [`Action::Abstain`]. A claim devolvida entra
    /// como [`Provenance::Observed`] com autoridade `≤ 120`; se o orçamento
    /// acabou, ou o pedido já foi sondado neste turno, devolve `None` e a
    /// abstenção permanece a saída válida.
    pub fn investigate_abstention<F>(&mut self, outcome: &Outcome, probe: F) -> Option<Claim>
    where
        F: FnMut(&ProbeRequest) -> Option<Claim>,
    {
        if outcome.coherence.action != Action::Abstain {
            return None;
        }
        let req = match &outcome.task {
            Task::Fact { subject, relation } => {
                ProbeRequest::new(subject.clone(), relation.clone())
            }
            other => ProbeRequest::new("task", other.kind()),
        };
        match self.abd.investigate(&req, probe) {
            AbdDecision::Answer(claim) => Some(claim),
            AbdDecision::Abstain(_) => {
                // Anti-livelock: 3 turnos seguidos sem resolver a mesma classe de
                // dúvida não são investigação — viram golpe no supervisor, que
                // rebaixa `Act`/`Propose` para `Cite`.
                if self.abd.unresolved_streak() >= abd::ABD_LIVELOCK_STREAK {
                    self.degradation
                        .observe(DegradationSignal::HighSelfPredictionError);
                    self.abd.note_resolution();
                }
                None
            }
        }
    }

    /// Sessão de sondagem corrente.
    pub fn abd(&self) -> &AbdSession {
        &self.abd
    }

    /// Latch de degradação corrente.
    pub fn degradation(&self) -> &DegradationLatch {
        &self.degradation
    }

    /// Alimenta o supervisor com um sinal de degradação.
    pub fn observe_degradation(&mut self, signal: DegradationSignal) -> DegradationMode {
        self.degradation.observe(signal)
    }

    /// Reabre o latch **somente** com sanção humana (`255`).
    pub fn hitl_reset(&mut self, authority: u8) -> bool {
        self.degradation.hitl_reset(authority)
    }

    /// Atalho: resolve SAT.
    pub fn satisfy(
        &mut self,
        n: usize,
        clauses: Vec<crate::core::logic_pipeline::Clause3>,
    ) -> Outcome {
        self.run(&Task::Satisfy { n, clauses })
    }

    /// Atalho: resolve QUBO.
    pub fn optimize(&mut self, n: usize, j: Vec<f64>, h: Vec<f64>) -> Outcome {
        self.run(&Task::Optimize { n, j, h })
    }

    /// Certificado do `T1` a partir da coerência (para o SGDB/API).
    pub fn bridge_certificate(&self, outcome: &Outcome) -> BridgeCertificate {
        BridgeCertificate {
            energy: 0.0,
            gap: outcome.coherence.support,
            violations: outcome.coherence.contradictions as u32,
        }
    }

    /// Serializa o estado do agente para diagnóstico.
    pub fn status_json(&self) -> Json {
        Json::obj([
            ("experts", Json::num(self.experts.len() as f64)),
            ("runs", Json::num(self.metrics.runs as f64)),
            ("steps", Json::num(self.metrics.steps as f64)),
            ("acts", Json::num(self.metrics.acts as f64)),
            ("abstentions", Json::num(self.metrics.abstentions as f64)),
            ("correct", Json::num(self.metrics.correct as f64)),
            ("wrong", Json::num(self.metrics.wrong as f64)),
            (
                "weights",
                Json::Arr(
                    self.experts
                        .iter()
                        .map(|e| {
                            Json::obj([
                                ("expert", Json::str(e.id().label())),
                                (
                                    "weight",
                                    Json::num(f64::from(self.router.weight_of(e.id()))),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }
}

#[cfg(feature = "ablation-hooks")]
fn ablation_off(var: &str) -> bool {
    std::env::var(var).map(|v| v == "off").unwrap_or(false)
}

#[cfg(not(feature = "ablation-hooks"))]
const fn ablation_off(_var: &str) -> bool {
    false
}
