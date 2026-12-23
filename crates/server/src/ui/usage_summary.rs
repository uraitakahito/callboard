//! 使用量（トークンの数と額）の行を、全体・役割ごと・課題ごとにまとめる計算。外に触らない純な計算（DB も HTTP も触らない）。
//!
//! - 行は、castlist の `ListUsage` の行（セッション 1 人の、同じ種類の API リクエストのまとめ。区間は UTC の時の内で、長さは送り手が決める:
//!   roster は UTC の 10 分の枠ごと。前の行は 1 時間の枠ごと）。同じセッション・同じ枠・同じ種類の行は 2 つ以上在りうるので、数は足し、最大の total input tokens は大きい方を取り、段は番号ごとに足す。
//! - main の API リクエスト（`agent` が無い）と、subagent のリクエスト（`agent` が agent type）を分ける。total input tokens の数（中央・上から 1 割・最大の total input tokens・
//!   200k 以上のリクエスト）は、main の API リクエストだけで出す（subagent は自分の短い文脈で動くので、混ぜると中央が下がる）。
//! - 中央と上から 1 割は、段（25k 刻み）から出す近い値: リクエストを total input tokens の小さい順に並べた時の、その順位のリクエストが入る段の下の端。
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// 役割と課題を読むラベルの鍵。課題は `tpm.subject` を先に見て、無ければ `tpm.key`。
pub(super) const ROLE: &str = "tpm.role";
const SUBJECT: &str = "tpm.subject";
const KEY: &str = "tpm.key";

/// 段の幅（トークン）。段 n は、total input tokens が n×25,000 以上 (n+1)×25,000 未満（40 は 1,000,000 以上）。
pub const BUCKET_WIDTH: i64 = 25_000;

/// 最後の段（1,000,000 以上）。
pub const LAST_BUCKET: i32 = 40;

/// 200k 以上のリクエストの、初めの段（8×25,000 = 200,000）。
pub const OVER_BUCKET: i32 = 8;

/// total input tokens の段 1 つの、リクエストの数と額（100 万分の 1 ドル）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub bucket: i32,
    pub api_request_count: i64,
    pub cost: i64,
}

/// 数の 1 行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub session_id: String,
    /// 区間の始めの時刻（castlist の `fromAt`。行にまとめたリクエストの、初めのリクエストの時刻。UNIX の時からの秒。秒より下は切り捨て）。
    pub from_at: i64,
    /// 区間の終わりの時刻（castlist の `toAt`。行にまとめたリクエストの、終わりのリクエストの時刻。UNIX の時からの秒。秒より下は切り捨て）。
    pub to_at: i64,
    /// model の名（castlist の行の `model`）。
    pub model: String,
    /// agent type の名（castlist の行の `agent`）。main の API リクエストなら無い。subagent かは [`Row::helper`] で見る。
    pub agent: Option<String>,
    /// 行のリクエストの effort（castlist の行の `effort`。castlist 6.1.0 から。前に送った行と、effort の記録の無いリクエストには無い）。
    pub effort: Option<String>,
    pub api_request_count: i64,
    /// 額（100 万分の 1 ドル）。
    pub cost: i64,
    /// 区間の total input tokens の和（トークン。入力 ＋ cache の読みと書き。castlist の行の `totalInputTokens`）。
    pub total_input_tokens: i64,
    /// 区間の出力のトークンの和（castlist の行の `outputTokens`。Codex では考える分を含む）。
    pub output_tokens: i64,
    /// 最大の total input tokens（トークン）。
    pub peak_total_input_tokens: i64,
    pub buckets: Vec<Bucket>,
}

impl Row {
    /// subagent のリクエストか（castlist の行に `agent` が在る）。
    pub fn helper(&self) -> bool {
        self.agent.is_some()
    }
}

/// 行に出てきたセッション（役割と課題は、ラベルから読む）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub labels: HashMap<String, String>,
    /// セッションを動かす CLI の名（castlist の `cli`。`claude`・`codex`）。castlist が鍵の種類からも引けなければ無い。
    pub cli: Option<String>,
}

/// CLI の絞りの結果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CliPick {
    /// 絞った後の行（絞らなければ、みな）。
    pub rows: Vec<Row>,
    /// 行に出てきた CLI の名と、その CLI のセッションの数（名の順）。
    pub clis: Vec<(String, usize)>,
    /// CLI の分からない行の数（`sessions` に無いか、`cli` の無いセッションの行）。「すべて」にだけ入る。
    pub unknown_rows: usize,
}

/// 行を、セッションの CLI で絞り込む（`cli` が無ければ絞り込まない）。CLI の分からない行は、名を選んだ時には入れない。
pub fn pick_cli(rows: Vec<Row>, sessions: &[Session], cli: Option<&str>) -> CliPick {
    let of: HashMap<&str, &str> = sessions
        .iter()
        .filter_map(|s| s.cli.as_deref().map(|c| (s.id.as_str(), c)))
        .collect();
    let mut clis: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut unknown_rows = 0;
    for row in &rows {
        match of.get(row.session_id.as_str()) {
            Some(c) => {
                clis.entry(c).or_default().insert(row.session_id.as_str());
            }
            None => unknown_rows += 1,
        }
    }
    let clis = clis
        .into_iter()
        .map(|(c, ids)| (c.to_owned(), ids.len()))
        .collect();
    let rows = match cli {
        None => rows,
        Some(cli) => rows
            .into_iter()
            .filter(|r| of.get(r.session_id.as_str()) == Some(&cli))
            .collect(),
    };
    CliPick {
        rows,
        clis,
        unknown_rows,
    }
}

/// effort（行の値）ごとの数の 1 行。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffortLine {
    /// effort の名。行に effort が無ければ無い（「記録なし」）。
    pub name: Option<String>,
    /// その effort の行を持つセッションの数（effort を替えたセッションは、どの effort にも数える）。
    pub sessions: usize,
    /// リクエストの数と額（main と subagent の計）。
    pub api_request_count: i64,
    pub cost: i64,
    /// total input tokens の和と、出力のトークンの和（main と subagent の計。最大の値は足さないので持たない）。
    pub total_input_tokens: i64,
    pub output_tokens: i64,
}

/// 行の effort ごとの数（額の大きい順、同じなら名の順で「記録なし」は後）。セッションの最新の値では補わない。
pub fn by_effort(rows: &[Row]) -> Vec<EffortLine> {
    let mut sums: BTreeMap<Option<&str>, (BTreeSet<&str>, EffortLine)> = BTreeMap::new();
    for row in rows {
        let (ids, sum) = sums.entry(row.effort.as_deref()).or_default();
        ids.insert(row.session_id.as_str());
        sum.api_request_count = sum.api_request_count.saturating_add(row.api_request_count);
        sum.cost = sum.cost.saturating_add(row.cost);
        sum.total_input_tokens = sum
            .total_input_tokens
            .saturating_add(row.total_input_tokens);
        sum.output_tokens = sum.output_tokens.saturating_add(row.output_tokens);
    }
    let mut lines: Vec<EffortLine> = sums
        .into_iter()
        .map(|(name, (ids, sum))| EffortLine {
            name: name.map(str::to_owned),
            sessions: ids.len(),
            ..sum
        })
        .collect();
    by_cost(&mut lines, |l| l.cost, |l| &l.name);
    lines
}

/// まとめた物。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub total: Total,
    /// 役割ごと（main の額の大きい順）。
    pub roles: Vec<Role>,
    /// 課題ごと（額の大きい順）。
    pub subjects: Vec<Subject>,
}

/// 全体。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Total {
    /// 行のあるセッションの数。
    pub sessions: usize,
    /// リクエストの数と額（main と subagent の計）。
    pub api_request_count: i64,
    pub cost: i64,
    pub helper_requests: i64,
    pub helper_cost: i64,
}

/// 役割（ラベル `tpm.role`）ごと。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Role {
    /// 役割の名。ラベルが無ければ無い。
    pub name: Option<String>,
    pub sessions: usize,
    /// main の API リクエストの数と額。
    pub api_request_count: i64,
    pub cost: i64,
    /// total input tokens の中央と、上から 1 割（そのリクエストが入る段の下の端。トークン）。main の API リクエストが無ければ無い。
    pub median: Option<i64>,
    pub p90: Option<i64>,
    /// main の API リクエストの、最大の total input tokens。
    pub peak_total_input_tokens: i64,
    /// main の API リクエストの、段のリクエストの数と額の計と、そのうち 200k 以上の段（[`OVER_BUCKET`] から）の分。
    pub bucket_requests: i64,
    pub bucket_cost: i64,
    pub over_requests: i64,
    pub over_cost: i64,
    /// subagent のリクエストの額。
    pub helper_cost: i64,
}

/// 課題（ラベル `tpm.subject`、無ければ `tpm.key`）ごと。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subject {
    /// 課題の名。どちらのラベルも無ければ無い。
    pub name: Option<String>,
    pub sessions: usize,
    /// リクエストの数と額（main と subagent の計）。
    pub api_request_count: i64,
    pub cost: i64,
    /// main の API リクエストの、最大の total input tokens。
    pub peak_total_input_tokens: i64,
}

/// 段ごとのリクエストの数と額（段の番号の順）。
type Buckets = BTreeMap<i32, (i64, i64)>;

/// 役割ごとに足していく物。
#[derive(Default)]
struct RoleSum<'a> {
    sessions: BTreeSet<&'a str>,
    api_request_count: i64,
    cost: i64,
    peak_total_input_tokens: i64,
    helper_cost: i64,
    /// main の API リクエストの段。
    buckets: Buckets,
}

/// 課題ごとに足していく物。
#[derive(Default)]
struct SubjectSum<'a> {
    sessions: BTreeSet<&'a str>,
    api_request_count: i64,
    cost: i64,
    peak_total_input_tokens: i64,
}

/// リクエストを total input tokens の小さい順に並べた時の、下から `num / den` の所のリクエスト（順位は切り上げ）が入る段の、下の端（トークン）。リクエストが 0 なら無い。
fn quantile(buckets: &Buckets, num: i64, den: i64) -> Option<i64> {
    let total = buckets.values().fold(0i64, |sum, (api_request_count, _)| {
        sum.saturating_add(*api_request_count)
    });
    if total <= 0 {
        return None;
    }
    let rank = (total.saturating_mul(num).saturating_add(den - 1) / den).max(1);
    let mut seen = 0i64;
    for (bucket, (api_request_count, _)) in buckets {
        seen = seen.saturating_add(*api_request_count);
        if seen >= rank {
            return Some(i64::from(*bucket) * BUCKET_WIDTH);
        }
    }
    None
}

/// 額の大きい順。同じ額なら名の順で、名の無い物（「無し」）を後ろに。
fn by_cost<T>(items: &mut [T], cost: impl Fn(&T) -> i64, name: impl Fn(&T) -> &Option<String>) {
    items.sort_by(|a, b| {
        cost(b)
            .cmp(&cost(a))
            .then_with(|| (name(a).is_none(), name(a)).cmp(&(name(b).is_none(), name(b))))
    });
}

/// 行とセッションから、全体・役割ごと・課題ごとの数を出す。`sessions` に無いセッションの行は、役割も課題も「無し」に入れる。
pub fn summarize(rows: &[Row], sessions: &[Session]) -> Summary {
    let labels: HashMap<&str, &HashMap<String, String>> = sessions
        .iter()
        .map(|a| (a.id.as_str(), &a.labels))
        .collect();
    let mut sessions = BTreeSet::new();
    let mut total = Total::default();
    let mut roles: BTreeMap<Option<&str>, RoleSum> = BTreeMap::new();
    let mut subjects: BTreeMap<Option<&str>, SubjectSum> = BTreeMap::new();
    for row in rows {
        let id = row.session_id.as_str();
        let label = |key: &str| labels.get(id).and_then(|l| l.get(key)).map(String::as_str);
        sessions.insert(id);
        total.api_request_count = total
            .api_request_count
            .saturating_add(row.api_request_count);
        total.cost = total.cost.saturating_add(row.cost);

        let role = roles.entry(label(ROLE)).or_default();
        role.sessions.insert(id);
        let subject = subjects
            .entry(label(SUBJECT).or_else(|| label(KEY)))
            .or_default();
        subject.sessions.insert(id);
        subject.api_request_count = subject
            .api_request_count
            .saturating_add(row.api_request_count);
        subject.cost = subject.cost.saturating_add(row.cost);

        if row.helper() {
            total.helper_requests = total.helper_requests.saturating_add(row.api_request_count);
            total.helper_cost = total.helper_cost.saturating_add(row.cost);
            role.helper_cost = role.helper_cost.saturating_add(row.cost);
            continue;
        }
        // total input tokens の数は、main の API リクエストだけ。
        role.api_request_count = role.api_request_count.saturating_add(row.api_request_count);
        role.cost = role.cost.saturating_add(row.cost);
        role.peak_total_input_tokens = role
            .peak_total_input_tokens
            .max(row.peak_total_input_tokens);
        subject.peak_total_input_tokens = subject
            .peak_total_input_tokens
            .max(row.peak_total_input_tokens);
        for b in row
            .buckets
            .iter()
            .filter(|b| (0..=LAST_BUCKET).contains(&b.bucket))
        {
            let sum = role.buckets.entry(b.bucket).or_default();
            sum.0 = sum.0.saturating_add(b.api_request_count);
            sum.1 = sum.1.saturating_add(b.cost);
        }
    }
    total.sessions = sessions.len();

    let mut roles: Vec<Role> = roles
        .into_iter()
        .map(|(name, sum)| {
            let add = |from: i32| {
                sum.buckets
                    .range(from..)
                    .fold((0i64, 0i64), |(api_request_count, cost), (_, b)| {
                        (
                            api_request_count.saturating_add(b.0),
                            cost.saturating_add(b.1),
                        )
                    })
            };
            let (bucket_requests, bucket_cost) = add(0);
            let (over_requests, over_cost) = add(OVER_BUCKET);
            Role {
                name: name.map(str::to_owned),
                sessions: sum.sessions.len(),
                api_request_count: sum.api_request_count,
                cost: sum.cost,
                median: quantile(&sum.buckets, 1, 2),
                p90: quantile(&sum.buckets, 9, 10),
                peak_total_input_tokens: sum.peak_total_input_tokens,
                bucket_requests,
                bucket_cost,
                over_requests,
                over_cost,
                helper_cost: sum.helper_cost,
            }
        })
        .collect();
    by_cost(&mut roles, |r| r.cost, |r| &r.name);
    let mut subjects: Vec<Subject> = subjects
        .into_iter()
        .map(|(name, sum)| Subject {
            name: name.map(str::to_owned),
            sessions: sum.sessions.len(),
            api_request_count: sum.api_request_count,
            cost: sum.cost,
            peak_total_input_tokens: sum.peak_total_input_tokens,
        })
        .collect();
    by_cost(&mut subjects, |s| s.cost, |s| &s.name);
    Summary {
        total,
        roles,
        subjects,
    }
}

/// 時（`to_at` を時の初めに切り下げた時刻。秒）ごとの、main の API リクエストの最大の total input tokens（時の順）。main の API リクエストの無い時は入れない。
pub fn context_by_hour(rows: &[Row]) -> Vec<(i64, i64)> {
    let mut hours: BTreeMap<i64, i64> = BTreeMap::new();
    for row in rows.iter().filter(|r| !r.helper()) {
        let hour = row.to_at - row.to_at.rem_euclid(3600);
        let max = hours.entry(hour).or_default();
        *max = (*max).max(row.peak_total_input_tokens);
    }
    hours.into_iter().collect()
}

/// セッションごとの、時（`to_at` を時の初めに切り下げた時刻。秒）ごとの額（main と subagent の計。時の順）。行の `from_at`〜`to_at` は
/// その行の最初と最後の API リクエストの時刻で、時の境ではないので、刻みには使わない。
pub fn cost_by_hour(rows: &[Row]) -> BTreeMap<String, Vec<(i64, i64)>> {
    let mut sessions: BTreeMap<String, BTreeMap<i64, i64>> = BTreeMap::new();
    for row in rows {
        let hour = row.to_at - row.to_at.rem_euclid(3600);
        let cost = sessions
            .entry(row.session_id.clone())
            .or_default()
            .entry(hour)
            .or_default();
        *cost = cost.saturating_add(row.cost);
    }
    sessions
        .into_iter()
        .map(|(id, hours)| (id, hours.into_iter().collect()))
        .collect()
}

/// 行列の地の色の段の境（升の額の、全体の額に対する比の %。下の端）。`[0]` 以上は段 3、`[1]` 以上は段 2、0 より大きければ段 1。
pub const HEAT: [i64; 2] = [10, 1];

/// 行列の升 1 つ（リクエストの数と額。額は 100 万分の 1 ドル）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub api_request_count: i64,
    pub cost: i64,
}

/// 行列の行。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatrixRow {
    /// 上の組は役割の名（ラベル `tpm.role`。無ければ無い）、下の組は agent type の名。
    pub name: Option<String>,
    /// 列（[`Matrix::models`]）の順の升。その行に、その model の行が無ければ無い。
    pub cells: Vec<Option<Cell>>,
    /// 行の計。
    pub total: Cell,
    /// 上の組だけ: その行の main の API リクエストを持つセッションの、effort ごとのセッションの数（effort は行の値を先に、無い行だけセッションの最新の値で補う。セッションの多い順、同じなら名の順）。effort の分からないセッションは数えない。
    pub efforts: Vec<(String, usize)>,
    /// 上の組だけ: その行の main の API リクエストを持つセッションの数（effort の分からないセッションも入れる）。下の組は 0。
    pub sessions: usize,
}

/// 「役割（main）と agent type」×「model」の行列。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matrix {
    /// 列: model の名と、その列の計（main と subagent）。列の額の大きい順、同じなら名の順。
    pub models: Vec<(String, Cell)>,
    /// 上の組: main の API リクエストを、役割ごとに（役割ごとの表と同じ並び: main の額の大きい順・同じなら名の順・「無し」は後ろ）。
    pub roles: Vec<MatrixRow>,
    /// 下の組: subagent のリクエストを、agent type ごとに（役割では分けない。額の大きい順・同じなら名の順）。
    pub helpers: Vec<MatrixRow>,
    /// 全体の計。
    pub total: Cell,
}

/// 升の地の色の段（1〜3）。全体の額が 0 か、升の額が 0 なら無い。
pub fn heat(cost: i64, whole: i64) -> Option<u8> {
    if whole <= 0 || cost <= 0 {
        return None;
    }
    // 比（%）と境を、割らずに比べる（cost × 100 ≥ whole × 境）。i128 なので溢れない。
    let part = i128::from(cost) * 100;
    let at = |percent: i64| i128::from(whole) * i128::from(percent);
    Some(if part >= at(HEAT[0]) {
        3
    } else if part >= at(HEAT[1]) {
        2
    } else {
        1
    })
}

/// 行とセッションと、セッションの id ごとの最新の effort から、行列を作る。`sessions` に無いセッションの行は、役割「無し」に入れる。
/// 役割の行の effort は、行の値（[`Row::effort`]）で数え、行に値が無い時だけセッションの最新の値で補う。
pub fn by_model(rows: &[Row], sessions: &[Session], efforts: &HashMap<String, String>) -> Matrix {
    let labels: HashMap<&str, &HashMap<String, String>> = sessions
        .iter()
        .map(|a| (a.id.as_str(), &a.labels))
        .collect();
    let mut total = Cell::default();
    let mut columns: BTreeMap<&str, Cell> = BTreeMap::new();
    let mut roles: BTreeMap<Option<&str>, LineSum> = BTreeMap::new();
    let mut helpers: BTreeMap<&str, LineSum> = BTreeMap::new();
    for row in rows {
        total.add(row);
        columns.entry(row.model.as_str()).or_default().add(row);
        let line = match &row.agent {
            Some(agent) => helpers.entry(agent.as_str()).or_default(),
            None => {
                let role = labels
                    .get(row.session_id.as_str())
                    .and_then(|l| l.get(ROLE))
                    .map(String::as_str);
                let line = roles.entry(role).or_default();
                line.sessions.insert(row.session_id.as_str());
                let effort = row
                    .effort
                    .as_deref()
                    .or_else(|| efforts.get(&row.session_id).map(String::as_str));
                if let Some(effort) = effort {
                    line.efforts
                        .entry(effort)
                        .or_default()
                        .insert(row.session_id.as_str());
                }
                line
            }
        };
        line.total.add(row);
        line.cells.entry(row.model.as_str()).or_default().add(row);
    }

    let mut models: Vec<(String, Cell)> = columns
        .into_iter()
        .map(|(model, cell)| (model.to_owned(), cell))
        .collect();
    // 額の大きい順、同じなら名の順（BTreeMap の順を、並べ替えで崩さない）。
    models.sort_by_key(|a| std::cmp::Reverse(a.1.cost));
    let order: Vec<&str> = models.iter().map(|(m, _)| m.as_str()).collect();
    let line = |name: Option<&str>, sum: LineSum, efforts: Vec<(String, usize)>| MatrixRow {
        name: name.map(str::to_owned),
        cells: order.iter().map(|m| sum.cells.get(m).copied()).collect(),
        total: sum.total,
        sessions: sum.sessions.len(),
        efforts,
    };

    let mut role_rows: Vec<MatrixRow> = roles
        .into_iter()
        .map(|(name, sum)| {
            let counts = count_efforts(&sum.efforts);
            line(name, sum, counts)
        })
        .collect();
    by_cost(&mut role_rows, |r| r.total.cost, |r| &r.name);
    let mut helper_rows: Vec<MatrixRow> = helpers
        .into_iter()
        .map(|(name, sum)| line(Some(name), sum, Vec::new()))
        .collect();
    by_cost(&mut helper_rows, |r| r.total.cost, |r| &r.name);
    Matrix {
        models,
        roles: role_rows,
        helpers: helper_rows,
        total,
    }
}

impl Cell {
    fn add(&mut self, row: &Row) {
        self.api_request_count = self.api_request_count.saturating_add(row.api_request_count);
        self.cost = self.cost.saturating_add(row.cost);
    }
}

/// 行列の行 1 つに足していく物。
#[derive(Default)]
struct LineSum<'a> {
    /// model ごとの升。
    cells: BTreeMap<&'a str, Cell>,
    total: Cell,
    /// 行のリクエストを持つセッション（上の組だけ使う）。
    sessions: BTreeSet<&'a str>,
    /// effort ごとの、その effort のリクエストを持つセッション（上の組だけ使う）。
    efforts: BTreeMap<&'a str, BTreeSet<&'a str>>,
}

/// effort ごとのセッションの数（セッションの多い順、同じなら名の順）。effort の分からないセッションは数えない。
fn count_efforts(efforts: &BTreeMap<&str, BTreeSet<&str>>) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = efforts
        .iter()
        .map(|(effort, ids)| ((*effort).to_owned(), ids.len()))
        .collect();
    // 安定な並べ替えなので、同じ数の間は名の順のまま。
    out.sort_by_key(|a| std::cmp::Reverse(a.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, labels: &[(&str, &str)]) -> Session {
        Session {
            id: id.to_owned(),
            cli: None,
            labels: labels
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    /// main の API リクエストの行。額は、段の額の計。
    fn main(session_id: &str, peak_total_input_tokens: i64, buckets: &[(i32, i64, i64)]) -> Row {
        Row {
            session_id: session_id.to_owned(),
            from_at: 0,
            to_at: 0,
            model: "claude-opus-5-5".to_owned(),
            agent: None,
            effort: None,
            api_request_count: buckets.iter().map(|b| b.1).sum(),
            cost: buckets.iter().map(|b| b.2).sum(),
            total_input_tokens: 0,
            output_tokens: 0,
            peak_total_input_tokens,
            buckets: buckets
                .iter()
                .map(|&(bucket, api_request_count, cost)| Bucket {
                    bucket,
                    api_request_count,
                    cost,
                })
                .collect(),
        }
    }

    fn helper(session_id: &str, peak_total_input_tokens: i64, buckets: &[(i32, i64, i64)]) -> Row {
        Row {
            agent: Some("Explore".to_owned()),
            ..main(session_id, peak_total_input_tokens, buckets)
        }
    }

    #[test]
    fn 行が無ければ_どの数も_0_で_表は空() {
        assert_eq!(summarize(&[], &[]), Summary::default());
        // セッションだけ在って行が無くても、数えない。
        let summary = summarize(&[], &[session("a", &[("tpm.role", "se")])]);
        assert_eq!(summary, Summary::default());
    }

    #[test]
    fn 中央と上から_1_割は_その順位のリクエストが入る段の下の端() {
        let sessions = [session("a", &[("tpm.role", "se")])];
        // 10 リクエスト: 段 0 に 1・段 1 に 1・段 2 に 2・段 4 に 4・段 9 に 2。5 番目は段 4、9 番目は段 9。
        let rows = [
            main("a", 60_000, &[(0, 1, 10), (1, 1, 10), (2, 2, 20)]),
            main("a", 230_000, &[(4, 4, 40), (9, 2, 20)]),
        ];
        let role = &summarize(&rows, &sessions).roles[0];
        assert_eq!(role.median, Some(100_000));
        assert_eq!(role.p90, Some(225_000));
        // 1 リクエストだけなら、どちらもそのリクエストの段。段 40（1,000k 以上）の下の端は 1,000k。
        let role = &summarize(&[main("a", 1_200_000, &[(40, 1, 5)])], &sessions).roles[0];
        assert_eq!(role.median, Some(1_000_000));
        assert_eq!(role.p90, Some(1_000_000));
        // 2 リクエストなら、中央は下のリクエスト（1 番目）、上から 1 割は上のリクエスト（2 番目）。
        let role = &summarize(&[main("a", 60_000, &[(0, 1, 5), (2, 1, 5)])], &sessions).roles[0];
        assert_eq!(role.median, Some(0));
        assert_eq!(role.p90, Some(50_000));
        // 段は、行に並んだ順でなく番号の順に見る。
        let role = &summarize(&[main("a", 60_000, &[(2, 1, 5), (0, 2, 5)])], &sessions).roles[0];
        assert_eq!(role.median, Some(0));
        assert_eq!(role.p90, Some(50_000));
    }

    #[test]
    fn 同じ時の行は_数を足し_最大の_total_input_tokens_は大きい方_段は番号ごとに足す() {
        let sessions = [session("a", &[("tpm.role", "se"), ("tpm.key", "t-1")])];
        let rows = [
            main("a", 61_000, &[(1, 1, 500), (2, 2, 1_000)]),
            main("a", 230_000, &[(2, 1, 300), (9, 2, 700)]),
            main("a", 40_000, &[(1, 1, 100)]),
        ];
        let summary = summarize(&rows, &sessions);
        assert_eq!(summary.total.sessions, 1);
        assert_eq!(summary.total.api_request_count, 7);
        assert_eq!(summary.total.cost, 2_600);
        let role = &summary.roles[0];
        assert_eq!(
            (role.sessions, role.api_request_count, role.cost),
            (1, 7, 2_600)
        );
        assert_eq!(role.peak_total_input_tokens, 230_000);
        // 段 1 に 2・段 2 に 3・段 9 に 2。4 番目は段 2、7 番目は段 9。
        assert_eq!(role.median, Some(50_000));
        assert_eq!(role.p90, Some(225_000));
        assert_eq!(summary.subjects[0].peak_total_input_tokens, 230_000);
    }

    #[test]
    fn 二十万を越えたリクエストは_段_8_からのリクエストの数と額() {
        let sessions = [session("a", &[("tpm.role", "se")])];
        // 段 7（175k〜200k）は越えていない。段 8（200k〜）から。
        let rows = [main(
            "a",
            990_000,
            &[(0, 5, 50), (7, 2, 200), (8, 1, 300), (39, 2, 450)],
        )];
        let role = &summarize(&rows, &sessions).roles[0];
        assert_eq!((role.bucket_requests, role.over_requests), (10, 3));
        assert_eq!((role.bucket_cost, role.over_cost), (1_000, 750));
        // 0〜40 の外の段は数えない。
        let role = &summarize(
            &[main("a", 10, &[(41, 3, 30), (-1, 1, 10), (0, 1, 5)])],
            &sessions,
        )
        .roles[0];
        assert_eq!((role.bucket_requests, role.over_requests), (1, 0));
        assert_eq!(role.median, Some(0));
    }

    #[test]
    fn main_と_subagent_を分け_total_input_tokens_の数は_main_だけで出す() {
        let sessions = [session("a", &[("tpm.role", "se"), ("tpm.key", "t-1")])];
        let rows = [
            main("a", 120_000, &[(4, 2, 2_000)]),
            // subagent は短い文脈で多くリクエストを送る。混ぜると、中央は段 0 になる。
            helper("a", 900_000, &[(0, 8, 800), (36, 1, 200)]),
        ];
        let summary = summarize(&rows, &sessions);
        assert_eq!(
            summary.total,
            Total {
                sessions: 1,
                api_request_count: 11,
                cost: 3_000,
                helper_requests: 9,
                helper_cost: 1_000,
            }
        );
        let role = &summary.roles[0];
        assert_eq!(
            (role.api_request_count, role.cost, role.helper_cost),
            (2, 2_000, 1_000)
        );
        assert_eq!(role.median, Some(100_000));
        assert_eq!(role.p90, Some(100_000));
        assert_eq!(role.peak_total_input_tokens, 120_000);
        assert_eq!((role.bucket_requests, role.over_requests), (2, 0));
        // 課題ごとのリクエストの数と額は計。最大の total input tokens は main だけ。
        let subject = &summary.subjects[0];
        assert_eq!((subject.api_request_count, subject.cost), (11, 3_000));
        assert_eq!(subject.peak_total_input_tokens, 120_000);

        // subagent のリクエストだけの役割は、total input tokens の数が無い。
        let summary = summarize(&[helper("a", 30_000, &[(1, 4, 400)])], &sessions);
        let role = &summary.roles[0];
        assert_eq!(
            (role.sessions, role.api_request_count, role.cost),
            (1, 0, 0)
        );
        assert_eq!(
            (role.median, role.p90, role.peak_total_input_tokens),
            (None, None, 0)
        );
        assert_eq!(role.helper_cost, 400);
    }

    #[test]
    fn 役割と課題はラベルで分け_課題は_tpm_subject_を先に見て_額の大きい順に並べる() {
        let sessions = [
            session(
                "se1",
                &[
                    ("tpm.role", "se"),
                    ("tpm.subject", "t-new"),
                    ("tpm.key", "t-old"),
                ],
            ),
            session("se2", &[("tpm.role", "se"), ("tpm.key", "t-key")]),
            session("tpm", &[("tpm.role", "tpm")]),
            session("pm", &[]),
        ];
        let rows = [
            main("se1", 10, &[(0, 1, 100)]),
            main("se2", 10, &[(0, 1, 200)]),
            main("tpm", 10, &[(0, 1, 5_000)]),
            main("pm", 10, &[(0, 1, 10)]),
            // sessions に無いセッションの行は、役割も課題も「無し」。
            main("gone", 10, &[(0, 1, 20)]),
        ];
        let summary = summarize(&rows, &sessions);
        assert_eq!(summary.total.sessions, 5);
        let roles: Vec<(Option<&str>, usize, i64)> = summary
            .roles
            .iter()
            .map(|r| (r.name.as_deref(), r.sessions, r.cost))
            .collect();
        assert_eq!(
            roles,
            [(Some("tpm"), 1, 5_000), (Some("se"), 2, 300), (None, 2, 30)]
        );
        let subjects: Vec<(Option<&str>, usize, i64)> = summary
            .subjects
            .iter()
            .map(|s| (s.name.as_deref(), s.sessions, s.cost))
            .collect();
        assert_eq!(
            subjects,
            [
                (None, 3, 5_030),
                (Some("t-key"), 1, 200),
                (Some("t-new"), 1, 100),
            ]
        );
    }

    #[test]
    fn 額が同じなら_名の順で_無しを後ろに() {
        let sessions = [
            session("b", &[("tpm.role", "b"), ("tpm.key", "k-b")]),
            session("a", &[("tpm.role", "a"), ("tpm.key", "k-a")]),
            session("n", &[]),
        ];
        let rows = [
            main("n", 10, &[(0, 1, 100)]),
            main("b", 10, &[(0, 1, 100)]),
            main("a", 10, &[(0, 1, 100)]),
        ];
        let summary = summarize(&rows, &sessions);
        let roles: Vec<Option<&str>> = summary.roles.iter().map(|r| r.name.as_deref()).collect();
        assert_eq!(roles, [Some("a"), Some("b"), None]);
        let subjects: Vec<Option<&str>> =
            summary.subjects.iter().map(|s| s.name.as_deref()).collect();
        assert_eq!(subjects, [Some("k-a"), Some("k-b"), None]);
    }

    fn at(row: Row, to_at: i64) -> Row {
        Row {
            from_at: to_at,
            to_at,
            ..row
        }
    }

    #[test]
    fn 時ごとの最大の_total_input_tokens_は_main_のリクエストの大きい方を時の順に() {
        const H: i64 = 3600;
        let rows = [
            at(main("a", 120_000, &[(4, 1, 1)]), 3 * H + 1),
            at(main("a", 61_000, &[(2, 1, 1)]), H + 10),
            at(main("a", 230_000, &[(9, 1, 1)]), H + 2_000),
            // subagent のリクエストは数えない（その時に main の API リクエストが無ければ、その時は入れない）。
            at(helper("a", 900_000, &[(36, 1, 1)]), H + 5),
            at(helper("a", 900_000, &[(36, 1, 1)]), 2 * H + 5),
        ];
        assert_eq!(context_by_hour(&rows), [(H, 230_000), (3 * H, 120_000)]);
        assert!(context_by_hour(&[]).is_empty());
    }

    #[test]
    fn 時ごとの額は_セッションごとに_main_と_subagent_を足し_時の順に() {
        const H: i64 = 3600;
        let rows = [
            at(main("a", 0, &[(0, 1, 30)]), 3 * H + 1),
            at(main("a", 0, &[(0, 1, 10)]), H + 10),
            // 同じ時の main と subagent は足す。
            at(helper("a", 0, &[(0, 1, 5)]), H + 3_599),
            // 時の境ちょうどの行は、次の時。
            at(main("a", 0, &[(0, 1, 7)]), 2 * H),
            at(helper("b", 0, &[(0, 2, 4)]), H),
        ];
        let hours = cost_by_hour(&rows);
        assert_eq!(hours.len(), 2);
        assert_eq!(hours["a"], [(H, 15), (2 * H, 7), (3 * H, 30)]);
        assert_eq!(hours["b"], [(H, 4)]);
        assert!(cost_by_hour(&[]).is_empty());
    }

    // --- model と役割ごとの行列 ---

    /// model と agent type を決めた 1 行（段は 0 に、リクエストの数と額をみな入れる）。
    fn of(
        session_id: &str,
        model: &str,
        agent: Option<&str>,
        api_request_count: i64,
        cost: i64,
    ) -> Row {
        Row {
            model: model.to_owned(),
            agent: agent.map(str::to_owned),
            ..main(session_id, 0, &[(0, api_request_count, cost)])
        }
    }

    fn cell(api_request_count: i64, cost: i64) -> Option<Cell> {
        Some(Cell {
            api_request_count,
            cost,
        })
    }

    fn no_efforts() -> HashMap<String, String> {
        HashMap::new()
    }

    #[test]
    fn 行が無ければ_行列は空() {
        assert_eq!(by_model(&[], &[], &no_efforts()), Matrix::default());
        let sessions = [session("a", &[("tpm.role", "se")])];
        assert_eq!(by_model(&[], &sessions, &no_efforts()), Matrix::default());
    }

    #[test]
    fn 列は_model_の額の大きい順で_同じなら名の順_行と升と計を出す() {
        const OPUS: &str = "claude-opus-5-5";
        const FABLE: &str = "claude-fable-5-2";
        const HAIKU: &str = "claude-haiku-5-5";
        let sessions = [
            session("a", &[("tpm.role", "se")]),
            session("b", &[("tpm.role", "tpm")]),
            session("c", &[]),
        ];
        let rows = [
            of("a", OPUS, None, 3, 300),
            of("a", FABLE, None, 2, 400),
            of("b", OPUS, None, 1, 500),
            of("c", HAIKU, None, 1, 100),
            // subagent は、種類ごとに 1 行。役割（a と b）では分けない。
            of("a", OPUS, Some("general-purpose"), 4, 40),
            of("b", OPUS, Some("general-purpose"), 1, 10),
            of("a", HAIKU, Some("Explore"), 5, 5),
        ];
        let matrix = by_model(&rows, &sessions, &no_efforts());
        // 列の計: opus 850・fable 400・haiku 105。
        assert_eq!(
            matrix.models,
            vec![
                (
                    OPUS.to_owned(),
                    Cell {
                        api_request_count: 9,
                        cost: 850
                    }
                ),
                (
                    FABLE.to_owned(),
                    Cell {
                        api_request_count: 2,
                        cost: 400
                    }
                ),
                (
                    HAIKU.to_owned(),
                    Cell {
                        api_request_count: 6,
                        cost: 105
                    }
                ),
            ]
        );
        // 上の組は、役割ごとの表と同じ並び（main の額: se 700・tpm 500・無し 100）。
        let roles: Vec<_> = matrix
            .roles
            .iter()
            .map(|r| (r.name.as_deref(), r.cells.clone(), r.total))
            .collect();
        assert_eq!(
            roles,
            vec![
                (
                    Some("se"),
                    vec![cell(3, 300), cell(2, 400), None],
                    Cell {
                        api_request_count: 5,
                        cost: 700
                    }
                ),
                (
                    Some("tpm"),
                    vec![cell(1, 500), None, None],
                    Cell {
                        api_request_count: 1,
                        cost: 500
                    }
                ),
                (
                    None,
                    vec![None, None, cell(1, 100)],
                    Cell {
                        api_request_count: 1,
                        cost: 100
                    }
                ),
            ]
        );
        // 下の組は、agent type ごと（額の大きい順）。
        let helpers: Vec<_> = matrix
            .helpers
            .iter()
            .map(|r| (r.name.as_deref(), r.cells.clone(), r.total, r.efforts.len()))
            .collect();
        assert_eq!(
            helpers,
            vec![
                (
                    Some("general-purpose"),
                    vec![cell(5, 50), None, None],
                    Cell {
                        api_request_count: 5,
                        cost: 50
                    },
                    0
                ),
                (
                    Some("Explore"),
                    vec![None, None, cell(5, 5)],
                    Cell {
                        api_request_count: 5,
                        cost: 5
                    },
                    0
                ),
            ]
        );
        assert_eq!(
            matrix.total,
            Cell {
                api_request_count: 17,
                cost: 1_355
            }
        );
    }

    #[test]
    fn 列の額が同じなら_model_の名の順_subagent_の額が同じなら種類の名の順() {
        let sessions = [session("a", &[("tpm.role", "se")])];
        let rows = [
            of("a", "m-b", None, 1, 100),
            of("a", "m-a", None, 1, 100),
            of("a", "m-a", Some("z"), 1, 7),
            of("a", "m-a", Some("y"), 1, 7),
        ];
        let matrix = by_model(&rows, &sessions, &no_efforts());
        let models: Vec<_> = matrix.models.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(models, ["m-a", "m-b"]);
        let helpers: Vec<_> = matrix.helpers.iter().map(|r| r.name.as_deref()).collect();
        assert_eq!(helpers, [Some("y"), Some("z")]);
    }

    #[test]
    fn 同じセッション_同じ時_同じ_model_の行は足す() {
        let sessions = [session("a", &[("tpm.role", "se")])];
        let rows = [of("a", "m", None, 3, 300), of("a", "m", None, 2, 200)];
        let matrix = by_model(&rows, &sessions, &no_efforts());
        assert_eq!(matrix.roles.len(), 1);
        assert_eq!(matrix.roles[0].cells, vec![cell(5, 500)]);
        assert_eq!(
            matrix.models,
            vec![(
                "m".to_owned(),
                Cell {
                    api_request_count: 5,
                    cost: 500
                }
            )]
        );
    }

    #[test]
    fn 段は全体の額に対する比で_10_以上は_3_1_以上は_2_0_より大きければ_1() {
        assert_eq!(heat(1_000, 10_000), Some(3));
        assert_eq!(heat(999, 10_000), Some(2));
        assert_eq!(heat(100, 10_000), Some(2));
        assert_eq!(heat(99, 10_000), Some(1));
        assert_eq!(heat(1, 10_000), Some(1));
        assert_eq!(heat(0, 10_000), None);
        assert_eq!(heat(10_000, 10_000), Some(3));
        // 全体の額が 0（額 0 でリクエストだけ在る期間）なら、どの升も段なし。
        assert_eq!(heat(0, 0), None);
        // 大きな額でも溢れない。
        assert_eq!(heat(i64::MAX / 2, i64::MAX), Some(3));
    }

    #[test]
    fn effort_は_行の_main_のリクエストを持つセッションを_effort_ごとに数え_多い順_同じなら名の順()
    {
        let sessions = [
            session("a", &[("tpm.role", "se")]),
            session("b", &[("tpm.role", "se")]),
            session("c", &[("tpm.role", "se")]),
            session("d", &[("tpm.role", "se")]),
            session("e", &[("tpm.role", "tpm")]),
        ];
        let rows = [
            of("a", "m", None, 1, 1),
            // 同じセッションの行が 2 つでも、セッションは 1 つ。
            of("a", "m2", None, 1, 1),
            of("b", "m", None, 1, 1),
            of("c", "m", None, 1, 1),
            // effort の分からないセッション（d）は数えない。
            of("d", "m", None, 1, 1),
            // subagent のリクエストだけのセッション（e）は、上の組の行を持たない。
            of("e", "m", Some("Explore"), 1, 1),
        ];
        let efforts: HashMap<String, String> = [
            ("a", "medium"),
            ("b", "low"),
            ("c", "medium"),
            ("e", "high"),
        ]
        .into_iter()
        .map(|(id, e)| (id.to_owned(), e.to_owned()))
        .collect();
        let matrix = by_model(&rows, &sessions, &efforts);
        assert_eq!(matrix.roles.len(), 1);
        assert_eq!(
            matrix.roles[0].efforts,
            vec![("medium".to_owned(), 2), ("low".to_owned(), 1)]
        );
        // 行のセッションの数は、effort の分からないセッション（d）も入れる（画面が、数えたセッションが足りないと分かるように）。
        assert_eq!(matrix.roles[0].sessions, 4);
        assert_eq!(matrix.helpers[0].sessions, 0);
        // 下の組は effort を持たない。
        assert!(matrix.helpers.iter().all(|r| r.efforts.is_empty()));

        // セッションの数が同じなら、名の順。
        let tie: HashMap<String, String> = [("a", "medium"), ("b", "high")]
            .into_iter()
            .map(|(id, e)| (id.to_owned(), e.to_owned()))
            .collect();
        let matrix = by_model(&rows[..3], &sessions, &tie);
        assert_eq!(
            matrix.roles[0].efforts,
            vec![("high".to_owned(), 1), ("medium".to_owned(), 1)]
        );
    }

    #[test]
    fn 額が_0_でも_リクエストの在る升は出す() {
        let sessions = [session("a", &[("tpm.role", "se")])];
        let matrix = by_model(&[of("a", "m", None, 2, 0)], &sessions, &no_efforts());
        assert_eq!(matrix.roles[0].cells, vec![cell(2, 0)]);
        assert_eq!(
            matrix.total,
            Cell {
                api_request_count: 2,
                cost: 0
            }
        );
    }

    // --- CLI と effort（castlist 6.1.0 の欄。AI-82） ---

    fn with_cli(id: &str, cli: Option<&str>) -> Session {
        Session {
            cli: cli.map(str::to_owned),
            ..session(id, &[("tpm.role", "se")])
        }
    }

    fn with_effort(row: Row, effort: Option<&str>) -> Row {
        Row {
            effort: effort.map(str::to_owned),
            ..row
        }
    }

    fn sum(rows: &[Row]) -> (i64, i64) {
        (
            rows.iter().map(|r| r.api_request_count).sum(),
            rows.iter().map(|r| r.cost).sum(),
        )
    }

    #[test]
    fn cli_で絞った_2_つと分からない行を足すと_みなに合い_みなは絞らない時と同じ() {
        let sessions = [
            with_cli("a", Some("claude")),
            with_cli("b", Some("codex")),
            with_cli("c", Some("claude")),
            // cli の分からないセッション（castlist が鍵の種類からも引けなかった）。
            with_cli("d", None),
        ];
        let rows = vec![
            of("a", "m", None, 1, 10),
            of("a", "m", Some("Explore"), 2, 20),
            of("b", "gpt", None, 3, 30),
            of("c", "m", None, 4, 40),
            of("d", "m", None, 5, 50),
            // sessions に無いセッションの行も、分からない行。
            of("x", "m", None, 6, 60),
        ];
        let all = pick_cli(rows.clone(), &sessions, None);
        assert_eq!(all.rows, rows);
        assert_eq!(all.unknown_rows, 2);
        assert_eq!(
            all.clis,
            vec![("claude".to_owned(), 2), ("codex".to_owned(), 1)]
        );
        let claude = pick_cli(rows.clone(), &sessions, Some("claude"));
        let codex = pick_cli(rows.clone(), &sessions, Some("codex"));
        assert_eq!(sum(&claude.rows), (7, 70));
        assert_eq!(sum(&codex.rows), (3, 30));
        let unknown: Vec<Row> = rows
            .iter()
            .filter(|r| ["d", "x"].contains(&r.session_id.as_str()))
            .cloned()
            .collect();
        let (n, cost) = sum(&all.rows);
        assert_eq!(
            (n, cost),
            (
                sum(&claude.rows).0 + sum(&codex.rows).0 + sum(&unknown).0,
                sum(&claude.rows).1 + sum(&codex.rows).1 + sum(&unknown).1
            )
        );
        // 選んだ名の答えでも、名の候補と分からない行の数は、みなの物（絞りの下に出す数が替わらない）。
        assert_eq!(claude.clis, all.clis);
        assert_eq!(claude.unknown_rows, 2);
        // 行に出てこない名を選んだら、行は無い。
        assert!(pick_cli(rows, &sessions, Some("other")).rows.is_empty());
    }

    #[test]
    fn effort_ごとの数は_行の値で数え_無い行は記録なしにして_額の大きい順() {
        let rows = [
            with_effort(of("a", "m", None, 1, 10), Some("high")),
            with_effort(of("a", "m", Some("Explore"), 2, 20), Some("high")),
            // 同じセッションが effort を替えたら、どちらにも数える。
            with_effort(of("a", "m", None, 3, 30), Some("medium")),
            with_effort(of("b", "m", None, 4, 5), Some("medium")),
            with_effort(of("c", "m", None, 5, 1), None),
        ];
        let lines = by_effort(&rows);
        let names: Vec<Option<&str>> = lines.iter().map(|l| l.name.as_deref()).collect();
        assert_eq!(names, [Some("medium"), Some("high"), None]);
        assert_eq!(
            lines[0],
            EffortLine {
                name: Some("medium".to_owned()),
                sessions: 2,
                api_request_count: 7,
                cost: 35,
                total_input_tokens: 0,
                output_tokens: 0,
            }
        );
        assert_eq!(
            (lines[1].sessions, lines[1].api_request_count, lines[1].cost),
            (1, 3, 30)
        );
        assert_eq!(
            (lines[2].sessions, lines[2].api_request_count, lines[2].cost),
            (1, 5, 1)
        );
        // 計は行の計に合う。
        assert_eq!(lines.iter().map(|l| l.cost).sum::<i64>(), sum(&rows).1);
        assert!(by_effort(&[]).is_empty());
    }

    /// 入力（total input tokens）と出力のトークンを決めた行。
    fn with_tokens(row: Row, total_input_tokens: i64, output_tokens: i64) -> Row {
        Row {
            total_input_tokens,
            output_tokens,
            ..row
        }
    }

    #[test]
    fn effort_ごとの数は_トークンを足し_回数と額が同じでもトークンで比べられる() {
        // Codex の gpt 系は額が 0 なので、回数が同じだとトークンでしか比べられない。
        let rows = [
            with_tokens(
                with_effort(of("a", "gpt", None, 2, 0), Some("high")),
                300_000,
                9_000,
            ),
            with_tokens(
                with_effort(of("a", "gpt", Some("Explore"), 1, 0), Some("high")),
                50_000,
                1_000,
            ),
            with_tokens(
                with_effort(of("b", "gpt", None, 3, 0), Some("medium")),
                120_000,
                2_000,
            ),
            with_tokens(with_effort(of("c", "gpt", None, 3, 0), None), 10_000, 500),
        ];
        let lines = by_effort(&rows);
        let got: Vec<(Option<&str>, i64, i64, i64, i64)> = lines
            .iter()
            .map(|l| {
                (
                    l.name.as_deref(),
                    l.api_request_count,
                    l.cost,
                    l.total_input_tokens,
                    l.output_tokens,
                )
            })
            .collect();
        // 額が同じ（0）なら名の順で、記録なしは後。
        assert_eq!(
            got,
            [
                (Some("high"), 3, 0, 350_000, 10_000),
                (Some("medium"), 3, 0, 120_000, 2_000),
                (None, 3, 0, 10_000, 500),
            ]
        );
        // 計は行の計に合う。
        assert_eq!(
            lines.iter().map(|l| l.total_input_tokens).sum::<i64>(),
            480_000
        );
        assert_eq!(lines.iter().map(|l| l.output_tokens).sum::<i64>(), 12_500);
    }

    #[test]
    fn 役割の行の_effort_は_行の値を先に使い_無い行だけ最新の値で補う() {
        let sessions = [
            session("a", &[("tpm.role", "se")]),
            session("b", &[("tpm.role", "se")]),
            session("c", &[("tpm.role", "se")]),
        ];
        let rows = [
            // 行の値（high）が、最新の値（low）より先。
            with_effort(of("a", "m", None, 1, 1), Some("high")),
            // 前の行（effort 無し）は、最新の値で補う。
            of("b", "m", None, 1, 1),
            // 同じセッションの、effort の違う行。
            with_effort(of("c", "m", None, 1, 1), Some("high")),
            with_effort(of("c", "m", None, 1, 1), Some("medium")),
        ];
        let efforts: HashMap<String, String> = [("a", "low"), ("b", "medium")]
            .into_iter()
            .map(|(id, e)| (id.to_owned(), e.to_owned()))
            .collect();
        let matrix = by_model(&rows, &sessions, &efforts);
        assert_eq!(
            matrix.roles[0].efforts,
            vec![("high".to_owned(), 2), ("medium".to_owned(), 2)]
        );
        assert_eq!(matrix.roles[0].sessions, 3);
    }
}
