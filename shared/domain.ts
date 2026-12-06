import { DIMENSIONS, FAILURE_MODES, emptyReview, evalRunSchema, uid, workspaceSchema, type EvalRun, type FailureModeId, type Project, type Review, type Rule, type Task, type Version, type Workspace } from './model';
import { analyzeTrajectory } from './trajectory';

export type Tab = 'setup' | 'requirements' | 'rules' | 'review' | 'export';
export type Issue = { key: string; message: string; tab: Tab; target?: string };

const nonempty = (s: string) => !!s.trim();
const placeholder = (s: string) => /示例|请替换|待填写/.test(s);
const round2 = (n: number) => Math.round(n * 100) / 100;

export function validateTask(t: Task): Issue[] {
  const issues: Issue[] = [];
  const add = (key: string, message: string, tab: Tab, target?: string) => issues.push({ key, message, tab, target });
  const fields: [keyof Task, string][] = [['title', '任务名称'], ['brief', '任务简述'], ['engine', '引擎'], ['engineVersion', '引擎版本'], ['platform', '目标平台'], ['baseline', '仓库基线'], ['scene', '运行入口/场景'], ['seed', '随机种子'], ['hardware', '评测设备'], ['protocol', '运行协议'], ['constraints', '工具与资产约束'], ['deliverables', '交付物']];
  fields.forEach(([key, label]) => {
    if (!nonempty(String(t[key]))) add(String(key), `补全${label}`, 'setup', String(key));
    else if (['baseline', 'scene', 'hardware'].includes(key) && placeholder(String(t[key]))) add(String(key), `替换${label}中的示例信息`, 'setup', String(key));
  });
  if (!Number.isInteger(t.timeBudget) || t.timeBudget < 1 || t.timeBudget > 10080) add('timeBudget', '时间预算须为 1–10080 分钟的整数', 'setup', 'timeBudget');
  if (!Number.isFinite(t.passThreshold) || t.passThreshold < 0 || t.passThreshold > 100) add('passThreshold', '通过阈值须为 0–100', 'setup', 'passThreshold');
  if (!t.requirements.length) add('no-req', '至少添加一条需求', 'requirements');
  if (!t.rules.length) add('no-rule', '至少添加一条评测规则', 'rules');
  const ids = new Set<string>();
  t.requirements.forEach(r => {
    if (ids.has(r.id)) add(`dup-${r.id}`, `${r.id} 需求 ID 重复`, 'requirements', r.id);
    ids.add(r.id);
    (['title', 'description', 'steps', 'acceptance'] as const).forEach(k => {
      if (!nonempty(r[k])) add(`${r.id}-${k}`, `${r.id} 缺少${({ title: '名称', description: '描述', steps: '观察步骤', acceptance: '验收条件' })[k]}`, 'requirements', r.id);
    });
    if (!t.rules.some(rule => rule.requirementIds.includes(r.id))) add(`uncovered-${r.id}`, `${r.id} 尚未被规则覆盖`, 'rules');
  });
  const ruleIds = new Set<string>();
  t.rules.forEach(r => {
    if (ruleIds.has(r.id)) add(`dup-rule-${r.id}`, `${r.id} 规则 ID 重复`, 'rules', r.id);
    ruleIds.add(r.id);
    if (!nonempty(r.title)) add(`${r.id}-title`, `${r.id} 缺少规则名称`, 'rules', r.id);
    if (!r.requirementIds.length) add(`${r.id}-ref`, `${r.id} 尚未关联需求`, 'rules', r.id);
    r.requirementIds.forEach(id => { if (!ids.has(id)) add(`${r.id}-${id}`, `${r.id} 引用了已不存在的 ${id}`, 'rules', r.id); });
    if (new Set(r.requirementIds).size !== r.requirementIds.length) add(`${r.id}-duplicate-ref`, `${r.id} 有重复需求关联`, 'rules', r.id);
    if (!Number.isFinite(r.weight) || r.weight <= 0 || r.weight > 100) add(`${r.id}-weight`, `${r.id} 权重须大于 0 且不超过 100`, 'rules', r.id);
    if (!nonempty(r.evidence)) add(`${r.id}-evidence`, `${r.id} 缺少证据要求`, 'rules', r.id);
    if (r.anchors.some(a => !nonempty(a))) add(`${r.id}-anchor`, `${r.id} 需补全 0–4 分锚点`, 'rules', r.id);
  });
  const total = t.rules.reduce((s, r) => s + r.weight, 0);
  if (Math.abs(total - 100) > 0.001) add('weights', `规则权重合计 ${Number(total.toFixed(2))}，应为 100`, 'rules');
  if (!t.rules.some(r => r.gate && r.dimension === '可运行性')) add('gate', '至少设置一条可运行性硬门槛', 'rules');
  return issues;
}

export function reviewSummary(task: Task, review: Review) {
  const marked = task.rules.filter(r => review.marks[r.id]?.score != null);
  const evidenced = marked.filter(r => nonempty(review.marks[r.id].evidence));
  const pending = task.rules.filter(r => review.marks[r.id]?.score == null || !nonempty(review.marks[r.id]?.evidence ?? ''));
  const score = round2(marked.reduce((s, r) => s + r.weight * review.marks[r.id].score! / 4, 0));
  const failedGates = task.rules.filter(r => r.gate && review.marks[r.id]?.score != null && review.marks[r.id].score! < 3);
  const valid = validateTask(task).length === 0;
  const complete = task.rules.length > 0 && !pending.length && nonempty(review.reviewer) && nonempty(review.submission) && valid;
  const verdict = !complete ? '待完成' : failedGates.length ? '不通过：硬门槛失败' : score >= task.passThreshold ? '通过' : '不通过：未达阈值';
  return { score, marked: marked.length, evidenced: evidenced.length, pending, failedGates, complete, valid, verdict };
}

export type DimensionScore = {
  dimension: Rule['dimension'];
  weight: number;
  earned: number;
  pct: number | null;
  ruleCount: number;
};

export type RunSummary = {
  score: number;
  marked: number;
  evidenced: number;
  pending: Rule[];
  failedGates: Rule[];
  gatePassed: boolean;
  complete: boolean;
  valid: boolean;
  verdict: '通过' | '不通过：硬门槛失败' | '不通过：未达阈值' | '待完成';
  dimensions: DimensionScore[];
};

export function runSummary(task: Task, run: EvalRun): RunSummary {
  const effectiveScore = (ruleId: string) => run.marks[ruleId]?.score ?? null;
  const effectiveEvidence = (ruleId: string) => run.marks[ruleId]?.evidence ?? '';
  const marked = task.rules.filter(r => effectiveScore(r.id) != null);
  const evidenced = marked.filter(r => nonempty(effectiveEvidence(r.id)));
  const pending = task.rules.filter(r => effectiveScore(r.id) == null || !nonempty(effectiveEvidence(r.id)));
  const score = round2(marked.reduce((s, r) => s + r.weight * effectiveScore(r.id)! / 4, 0));
  const failedGates = task.rules.filter(r => r.gate && effectiveScore(r.id) != null && effectiveScore(r.id)! < 3);
  const gatePassed = task.rules.filter(r => r.gate).every(r => (effectiveScore(r.id) ?? -1) >= 3);
  const valid = validateTask(task).length === 0;
  const hasReviewer = run.source === 'auto' || nonempty(run.reviewer);
  const complete = task.rules.length > 0 && !pending.length && hasReviewer && nonempty(run.label) && valid;
  const verdict: RunSummary['verdict'] = !complete
    ? '待完成'
    : failedGates.length
      ? '不通过：硬门槛失败'
      : score >= task.passThreshold
        ? '通过'
        : '不通过：未达阈值';

  const dimensions: DimensionScore[] = DIMENSIONS.map(dimension => {
    const group = task.rules.filter(r => r.dimension === dimension);
    const weight = round2(group.reduce((s, r) => s + r.weight, 0));
    const scoredGroup = group.filter(r => effectiveScore(r.id) != null);
    const earned = round2(scoredGroup.reduce((s, r) => s + r.weight * effectiveScore(r.id)! / 4, 0));
    const pct = weight > 0 && scoredGroup.length > 0 ? round2((earned / weight) * 100) : null;
    return { dimension, weight, earned, pct, ruleCount: group.length };
  }).filter(d => d.ruleCount > 0);

  return { score, marked: marked.length, evidenced: evidenced.length, pending, failedGates, gatePassed, complete, valid, verdict, dimensions };
}

export type RunComparisonRow = {
  run: EvalRun;
  summary: RunSummary;
  rank: number;
  deltaFromBaseline: number;
  agreement: AgreementMetrics;
};

export type RunComparison = {
  baselineRunId: string | null;
  rows: RunComparisonRow[];
  activeDimensions: Rule['dimension'][];
  bestByDimension: Partial<Record<Rule['dimension'], number>>;
  worstByDimension: Partial<Record<Rule['dimension'], number>>;
  bestScore: number | null;
  worstScore: number | null;
};

export function compareRuns(task: Task, runs: EvalRun[], baselineRunId?: string): RunComparison {
  if (!runs.length) {
    return { baselineRunId: null, rows: [], activeDimensions: [], bestByDimension: {}, worstByDimension: {}, bestScore: null, worstScore: null };
  }
  const computed = runs.map(run => ({
    run,
    summary: runSummary(task, run),
    agreement: agreementMetrics(task, run),
  }));
  const sorted = [...computed].sort((a, b) => {
    if (b.summary.score !== a.summary.score) return b.summary.score - a.summary.score;
    return Number(b.summary.gatePassed) - Number(a.summary.gatePassed);
  });
  const baseline = computed.find(x => x.run.id === baselineRunId) ?? sorted[0];
  const rows: RunComparisonRow[] = sorted.map((item, idx) => ({
    ...item,
    rank: idx + 1,
    deltaFromBaseline: round2(item.summary.score - baseline.summary.score),
  }));

  const activeDimensions = DIMENSIONS.filter(dim => task.rules.some(r => r.dimension === dim));
  const bestByDimension: Partial<Record<Rule['dimension'], number>> = {};
  const worstByDimension: Partial<Record<Rule['dimension'], number>> = {};
  for (const dim of activeDimensions) {
    const vals = rows
      .map(r => r.summary.dimensions.find(d => d.dimension === dim)?.pct)
      .filter((v): v is number => v != null);
    if (vals.length) {
      bestByDimension[dim] = Math.max(...vals);
      worstByDimension[dim] = Math.min(...vals);
    }
  }
  const scores = rows.map(r => r.summary.score);
  return {
    baselineRunId: baseline.run.id,
    rows,
    activeDimensions,
    bestByDimension,
    worstByDimension,
    bestScore: scores.length ? Math.max(...scores) : null,
    worstScore: scores.length ? Math.min(...scores) : null,
  };
}

export type FailureBreakdownItem = {
  modeId: FailureModeId;
  category: string;
  label: string;
  count: number;
  sharePct: number;
  byRun: Record<string, number>;
};

export function failureBreakdown(runs: EvalRun[]): { totalTags: number; items: FailureBreakdownItem[] } {
  const counts = new Map<FailureModeId, { count: number; byRun: Record<string, number> }>();
  let totalTags = 0;
  for (const run of runs) {
    for (const tag of run.failureTags) {
      totalTags += 1;
      const entry = counts.get(tag.modeId) ?? { count: 0, byRun: {} };
      entry.count += 1;
      entry.byRun[run.id] = (entry.byRun[run.id] ?? 0) + 1;
      counts.set(tag.modeId, entry);
    }
  }
  const items: FailureBreakdownItem[] = FAILURE_MODES
    .map(mode => {
      const entry = counts.get(mode.id);
      const count = entry?.count ?? 0;
      return {
        modeId: mode.id,
        category: mode.category,
        label: mode.label,
        count,
        sharePct: totalTags > 0 ? round2((count / totalTags) * 100) : 0,
        byRun: entry?.byRun ?? {},
      };
    })
    .filter(item => item.count > 0)
    .sort((a, b) => b.count - a.count);
  return { totalTags, items };
}

export type AgreementMetrics = {
  overlapCount: number;
  exactMatchCount: number;
  withinOneCount: number;
  exactMatchPct: number | null;
  withinOnePct: number | null;
  mae: number | null;
};

export function agreementMetrics(task: Task, run: EvalRun): AgreementMetrics {
  let overlapCount = 0;
  let exactMatchCount = 0;
  let withinOneCount = 0;
  let absErrorSum = 0;

  for (const rule of task.rules) {
    const human = run.marks[rule.id]?.score;
    const auto = run.autoMarks[rule.id]?.score;
    if (human == null || auto == null) continue;
    overlapCount += 1;
    const diff = Math.abs(human - auto);
    absErrorSum += diff;
    if (diff === 0) exactMatchCount += 1;
    if (diff <= 1) withinOneCount += 1;
  }

  return {
    overlapCount,
    exactMatchCount,
    withinOneCount,
    exactMatchPct: overlapCount > 0 ? round2((exactMatchCount / overlapCount) * 100) : null,
    withinOnePct: overlapCount > 0 ? round2((withinOneCount / overlapCount) * 100) : null,
    mae: overlapCount > 0 ? round2(absErrorSum / overlapCount) : null,
  };
}

export function comparisonMarkdown(task: Task, runs: EvalRun[]): string {
  const cmp = compareRuns(task, runs);
  const failures = failureBreakdown(runs);
  const header = `# ${task.title} — 多模型评测与失败归因报告\n\n- 引擎与环境：${task.engine} ${task.engineVersion} / ${task.platform}\n- 通过阈值：${task.passThreshold} 分（硬门槛规则须 ≥ 3/4）\n- 参与对比运行数：${runs.length}\n`;
  if (!cmp.rows.length) return `${header}\n暂无评测运行记录。\n`;

  const dimCols = cmp.activeDimensions.map(d => `${d}(%)`);
  const tableHeader = `| 排名 | 运行 / 模型 | 总分 | 相对基线 | 结论 | ${dimCols.join(' | ')} | 轨迹步数 | 成本($) |\n|---:|---|---:|---:|---|${dimCols.map(() => '---:').join('|')}|---:|---:|`;
  const tableRows = cmp.rows.map(row => {
    const dims = cmp.activeDimensions.map(dim => {
      const found = row.summary.dimensions.find(d => d.dimension === dim);
      return found?.pct != null ? `${found.pct.toFixed(1)}%` : '—';
    });
    const traj = analyzeTrajectory(row.run.trajectory);
    const delta = row.deltaFromBaseline === 0 ? '0.0' : `${row.deltaFromBaseline > 0 ? '+' : ''}${row.deltaFromBaseline.toFixed(1)}`;
    return `| ${row.rank} | ${row.run.label} (\`${row.run.modelId}\`) | **${row.summary.score.toFixed(1)}** | ${delta} | ${row.summary.verdict} | ${dims.join(' | ')} | ${traj.totalSteps} | ${row.run.costUsd.toFixed(2)} |`;
  });

  const failureSection = failures.items.length
    ? `\n## Failure Mode 失败模式分布（共 ${failures.totalTags} 项）\n\n| 分类 | 失败模式 | 频次 | 占比 |\n|---|---|---:|---:|\n` + failures.items.map(item => `| ${item.category} | ${item.label} | ${item.count} | ${item.sharePct.toFixed(1)}% |`).join('\n')
    : '\n## Failure Mode 失败模式分布\n\n暂无已标记的失败模式。\n';

  const agreementLines = cmp.rows
    .filter(r => r.agreement.overlapCount > 0)
    .map(r => `- **${r.run.label}**：覆盖 ${r.agreement.overlapCount} 项，Exact Match ${r.agreement.exactMatchPct}%，±1 一致率 ${r.agreement.withinOnePct}%，MAE ${r.agreement.mae}`);
  const agreementSection = agreementLines.length
    ? `\n## 人机一致性校准（Auto Judge vs 专家）\n\n${agreementLines.join('\n')}\n`
    : '';

  return `${header}\n## 模型横向对比矩阵\n\n${tableHeader}\n${tableRows.join('\n')}\n${failureSection}${agreementSection}`;
}

export function parseEvalRunJson(raw: string, task: Task): EvalRun {
  let parsed: unknown;
  try { parsed = JSON.parse(raw); }
  catch { throw new Error('导入文件不是有效的 JSON。'); }
  const result = evalRunSchema.safeParse(parsed);
  if (!result.success) {
    throw new Error(`评测运行 JSON 字段不合法：${result.error.issues[0]?.path.join('.') || 'run'}`);
  }
  const run = result.data;
  const ruleIds = new Set(task.rules.map(r => r.id));
  for (const key of Object.keys(run.marks)) {
    if (!ruleIds.has(key)) throw new Error(`运行结果引用了不存在的规则 ${key}。`);
  }
  for (const key of Object.keys(run.autoMarks)) {
    if (!ruleIds.has(key)) throw new Error(`自动预评引用了不存在的规则 ${key}。`);
  }
  return { ...run, id: uid() };
}

export function editTask(p: Project, task: Task): Project {
  return { ...p, task, review: emptyReview(), updatedAt: new Date().toISOString() };
}

export function freezeVersion(p: Project, reviewer: string, note: string): Project {
  if (validateTask(p.task).length) throw new Error('请先修复质量检查中的问题。');
  if (!reviewer.trim() || !note.trim()) throw new Error('填写确认专家和评审说明后才能冻结。');
  if (p.versions.length >= 100) throw new Error('单任务最多 100 个版本，请复制为新任务继续。');
  const v: Version = { id: uid(), number: Math.max(0, ...p.versions.map(v => v.number)) + 1, createdAt: new Date().toISOString(), reviewer: reviewer.trim(), note: note.trim(), task: structuredClone(p.task) };
  return { ...p, versions: [...p.versions, v], updatedAt: v.createdAt };
}

export function diffTasks(before: Task, after: Task): string[] {
  const result: string[] = [];
  const names: Record<string, string> = { title: '任务名称', brief: '任务简述', domain: '领域', difficulty: '难度', engine: '引擎', engineVersion: '引擎版本', platform: '平台', baseline: '仓库基线', scene: '运行入口', seed: '随机种子', timeBudget: '时间预算', hardware: '设备', protocol: '运行协议', constraints: '约束', deliverables: '交付物', passThreshold: '通过阈值' };
  Object.keys(names).forEach(k => { if (before[k as keyof Task] !== after[k as keyof Task]) result.push(`${names[k]}已修改`); });
  for (const [key, label] of [['requirements', '需求'], ['rules', '规则']] as const) {
    const prev = new Map(before[key].map(x => [x.id, x]));
    const next = new Map(after[key].map(x => [x.id, x]));
    prev.forEach((value, id) => { if (!next.has(id)) result.push(`删除${label} ${id}：${value.title}`); });
    next.forEach((value, id) => {
      if (!prev.has(id)) result.push(`新增${label} ${id}：${value.title}`);
      else if (JSON.stringify(prev.get(id)) !== JSON.stringify(value)) result.push(`修改${label} ${id}：${value.title}`);
    });
    if (before[key].map(x => x.id).join() !== after[key].map(x => x.id).join() && before[key].length === after[key].length && before[key].every(x => next.has(x.id))) result.push(`${label}顺序已修改`);
  }
  return result;
}

export function parseWorkspace(raw: string): Workspace {
  if (new TextEncoder().encode(raw).length > 10 * 1024 * 1024) throw new Error('文件不能超过 10 MB。');
  let json: unknown;
  try { json = JSON.parse(raw); } catch { throw new Error('文件不是有效的 JSON。'); }
  const parsed = workspaceSchema.safeParse(json);
  if (!parsed.success) throw new Error(`数据结构不符合备份协议：${parsed.error.issues[0]?.path.join('.') || '根对象'}。请导入本工具的工作区备份 JSON。`);
  const w = parsed.data;
  const ids = new Set<string>();
  w.projects.forEach(p => {
    if (ids.has(p.id) || p.id !== p.task.id) throw new Error('任务 ID 重复或项目与任务 ID 不一致。');
    ids.add(p.id);
    for (const task of [p.task, ...p.versions.map(v => v.task)]) {
      if (task.id !== p.id) throw new Error('版本快照的任务 ID 不一致。');
      if (new Set(task.requirements.map(r => r.id)).size !== task.requirements.length || new Set(task.rules.map(r => r.id)).size !== task.rules.length) throw new Error('需求或规则 ID 重复。');
    }
    if (new Set(p.versions.map(v => v.id)).size !== p.versions.length || new Set(p.versions.map(v => v.number)).size !== p.versions.length) throw new Error('版本 ID 或编号重复。');
    const ruleIds = new Set(p.task.rules.map(r => r.id));
    Object.keys(p.review.marks).forEach(key => { if (!ruleIds.has(key)) throw new Error('试评引用了不存在的规则。'); });
    const runIds = new Set<string>();
    (p.runs ?? []).forEach(run => {
      if (runIds.has(run.id)) throw new Error('运行记录 ID 重复。');
      runIds.add(run.id);
      Object.keys(run.marks).forEach(key => { if (!ruleIds.has(key)) throw new Error('运行记录引用了不存在的规则。'); });
      Object.keys(run.autoMarks).forEach(key => { if (!ruleIds.has(key)) throw new Error('自动预评引用了不存在的规则。'); });
    });
    p.versions.forEach(v => { if (validateTask(v.task).length) throw new Error('正式版本快照未通过质量检查。'); });
  });
  return w;
}

export function importProjects(raw: string): Project[] {
  return parseWorkspace(raw).projects.map(p => {
    const newId = uid();
    return {
      ...p,
      id: newId,
      task: { ...p.task, id: newId },
      versions: p.versions.map(v => ({ ...v, id: uid(), task: { ...v.task, id: newId } })),
      runs: (p.runs ?? []).map(r => ({ ...r, id: uid() })),
    };
  });
}
