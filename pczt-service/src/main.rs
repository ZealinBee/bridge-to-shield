use axum::{
    routing::{post},
    Json, Router,
};
use serde::{Serialize, Deserialize};
use pczt::roles::{
    creator::Creator,
    constructor::Constructor,
    io_finalizer::IoFinalizer,
    prover::Prover,
    tx_extractor::TransactionExtractor,
};
use zcash_protocol::consensus::BranchId;

#[derive(Deserialize)]
struct ProposeRequest {
    inputs: Vec<InputToSpend>,
    recipients: Vec<Recipient>,
    change_address: String,
}

#[derive(Serialize, Deserialize)]
struct InputToSpend {
    txin: TxIn,
    prevout: PrevOut,
}

#[derive(Serialize, Deserialize)]
struct Recipient {
    address: String,
    amount_zat: u64,
    memo: Option<String>,
}

// Placeholder types — these will match your TS types
#[derive(Serialize, Deserialize)]
struct TxIn { /* fields */ }

#[derive(Serialize, Deserialize)]
struct PrevOut { /* fields */ }

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/propose", post(propose))
        .route("/prove_orchard", post(prove_orchard))
        .route("/attach_signatures", post(attach_signatures))
        .route("/extract_tx", post(extract_tx));

    println!("PCZT server running on 0.0.0.0:9900");
    axum::Server::bind(&"0.0.0.0:9900".parse().unwrap())
        .serve(app.into_make_service())
        .await
        .unwrap();
}

async fn propose(Json(req): Json<ProposeRequest>) -> Json<serde_json::Value> {
    // 1. Create blank PCZT object
    let mut pczt = Creator::new(
        BranchId::Nu6.into(),
        10000000,  // expiry height
        1000,      // fee placeholder
        [0; 32],   // random seed
        [0; 32],   // orchard anchor placeholder
    ).build();

    // 2. Add inputs + outputs in constructor role
    let mut ctor = Constructor::new(pczt);

    for i in req.inputs {
        ctor.add_transparent_spend(i.txin, i.prevout)
            .expect("valid spend");
    }

    for r in req.recipients {
        ctor.add_orchard_output(r.address, r.amount_zat, r.memo);
    }

    ctor.add_transparent_change(req.change_address);

    // 3. Finalize construction
    pczt = ctor.finish();

    Json(serde_json::json!({
        "pczt": pczt  // serde will serialize it for TS
    }))
}

#[derive(Deserialize)]
struct PcztRequest {
    pczt: pczt::PCZT,
}

async fn prove_orchard(Json(req): Json<PcztRequest>) -> Json<serde_json::Value> {
    let mut prover = Prover::new(req.pczt);
    let pczt_with_proofs = prover.prove().expect("proving works");

    Json(serde_json::json!({
        "pczt": pczt_with_proofs
    }))
}

#[derive(Deserialize)]
struct SignReq {
    pczt: pczt::PCZT,
    signatures: Vec<String>,
}

async fn attach_signatures(Json(req): Json<SignReq>) -> Json<serde_json::Value> {
    let mut signer = pczt::roles::signer::Signer::new(req.pczt);

    signer.attach_signatures(req.signatures)
        .expect("valid signatures");

    let pczt = signer.finish();

    Json(serde_json::json!({ "pczt": pczt }))
}

async fn extract_tx(Json(req): Json<PcztRequest>) -> Json<serde_json::Value> {
    let mut extractor = TransactionExtractor::new(req.pczt);
    let raw = extractor.extract()
        .expect("extract tx failed")
        .as_hex(); // or serialize however needed

    Json(serde_json::json!({ "rawTx": raw }))
}
