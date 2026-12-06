import { z } from 'zod';
import { trajectoryStepSchema, type TrajectoryStep } from './trajectory';

export const DOMAINS = ['玩法逻辑', '图形与地形', '战斗与 AI', '游戏 UI', '性能优化', '完整小游戏'] as const;
export const METHODS = ['静态检查', '自动化运行', '性能采样', '视觉检查', '专家试玩'] as const;
export const DIMENSIONS = ['可运行性', '功能正确性', '视觉表现', '交互体验', '稳定性', '性能', '工程质量'] as const;
export const RUN_SOURCES = ['human', 'auto', 'hybrid'] as const;

export const FAILURE_MODES = [
  { id: 'plan-requirement-omission', category: '规划层', label: '需求遗漏', description: '未覆盖任务提示或核心验收条件中的关键需求。' },
  { id: 'plan-architecture-mismatch', category: '规划层', label: '架构拆解错误', description: '技术选型违反硬约束或模块职责设计存在根本缺陷。' },
  { id: 'plan-verification-gap', category: '规划层', label: '运行态验证缺失', description: '仅停留在静态代码检查，未执行 Play Mode / 交互 / 探针闭环验收。' },
  { id: 'tool-api-hallucination', category: '工具与执行层', label: 'Unity API 幻觉/版本错配', description: '调用不存在的 API、过时包接口或与目标 Unity/URP 版本不兼容。' },
  { id: 'tool-compile-loop', category: '工具与执行层', label: '编译报错死循环', description: '反复触发同一编译或运行时错误且未能有效收敛。' },
  { id: 'tool-invalid-args', category: '工具与执行层', label: '工具参数/路径错误', description: '工具调用参数非法、场景或资产引用路径缺失。' },
  { id: 'engine-shader-visual', category: '引擎专业层', label: 'Shader/视觉瑕疵', description: '存在亮缝、破面、光照错误、法线异常或视觉不符。' },
  { id: 'engine-lod-geometry', category: '引擎专业层', label: 'LOD 接缝/几何穿帮', description: 'LOD 边界裂缝、裙边穿帮、morph 跳变或物件穿模。' },
  { id: 'engine-ui-layout', category: '引擎专业层', label: 'UI 适配/事件绑定失效', description: '多分辨率越界重叠、文本裁切或输入/焦点事件未响应。' },
  { id: 'engine-perf-gc', category: '引擎专业层', label: '性能超预算/逐帧 GC', description: '存在每帧 GC 分配、全量重复 Dispatch 或 DrawCall/帧时间超标。' },
  { id: 'engine-spatial-semantic', category: '引擎专业层', label: '空间语义约束违背', description: '场景布点穿模、朝向/距离或功能区语义约束不满足。' },
  { id: 'engine-lifecycle-leak', category: '引擎专业层', label: '资源生命周期泄漏', description: '未释放 ComputeBuffer/RenderTexture 或重入状态污染。' },
] as const;

export type FailureModeId = typeof FAILURE_MODES[number]['id'];
export const FAILURE_MODE_IDS = FAILURE_MODES.map(m => m.id) as [FailureModeId, ...FailureModeId[]];

const text = z.string().max(16000);
const smallText = z.string().max(500);
const id = z.string().min(1).max(100);

export const requirementSchema = z.object({
  id, title: text, domain: z.enum(DOMAINS), priority: z.enum(['P0', 'P1', 'P2']),
  description: text, steps: text, acceptance: text,
}).strict();

export const ruleSchema = z.object({
  id, title: text, requirementIds: z.array(id).max(200), dimension: z.enum(DIMENSIONS),
  method: z.enum(METHODS), weight: z.number().finite(),
  gate: z.boolean(), visibility: z.enum(['private', 'public']), evidence: text,
  anchors: z.tuple([text, text, text, text, text]),
}).strict();

export const taskSchema = z.object({
  id, title: text, brief: text, domain: z.enum(DOMAINS), difficulty: z.enum(['基础', '进阶', '专家']),
  engine: text, engineVersion: text, platform: text, baseline: text, scene: text,
  seed: text, timeBudget: z.number().finite(), hardware: text,
  protocol: text, constraints: text, deliverables: text,
  passThreshold: z.number().finite(),
  requirements: z.array(requirementSchema).max(200), rules: z.array(ruleSchema).max(300),
}).strict();

export const markSchema = z.object({ score: z.number().int().min(0).max(4).nullable(), evidence: text }).strict();

export const autoMarkSchema = z.object({
  score: z.number().int().min(0).max(4),
  confidence: z.number().min(0).max(1),
  reasoning: text,
  evidence: text,
  verifier: z.enum(['unity_exec', 'vlm_judge', 'llm_judge', 'rule']),
  defects: z.array(smallText).max(30).default([]),
}).strict();

export const failureTagSchema = z.object({
  modeId: z.enum(FAILURE_MODE_IDS),
  stepIndex: z.number().int().min(0).optional(),
  ruleId: id.optional(),
  note: smallText.optional(),
}).strict();

export const runArtifactSchema = z.object({
  id,
  label: smallText,
  url: z.string().max(60000),
  kind: z.enum(['screenshot', 'log', 'metrics', 'diff']),
}).strict();

export const evalRunSchema = z.object({
  id,
  label: smallText,
  modelId: smallText,
  checkpoint: smallText.default(''),
  harnessVersion: smallText.default('game-eval-runner/2.0'),
  source: z.enum(RUN_SOURCES).default('human'),
  reviewer: text.default(''),
  evaluatedAt: text,
  costUsd: z.number().nonnegative().default(0),
  durationSec: z.number().nonnegative().default(0),
  marks: z.record(id, markSchema).default({}),
  autoMarks: z.record(id, autoMarkSchema).default({}),
  failureTags: z.array(failureTagSchema).max(100).default([]),
  trajectory: z.array(trajectoryStepSchema).max(500).default([]),
  artifacts: z.array(runArtifactSchema).max(24).default([]),
  notes: text.default(''),
}).strict();

export const reviewSchema = z.object({ reviewer: text, submission: text, notes: text, marks: z.record(id, markSchema) }).strict();

export const versionSchema = z.object({
  id, number: z.number().int().min(1), createdAt: text, reviewer: text.min(1), note: text.min(1), task: taskSchema,
}).strict();

export const projectSchema = z.object({
  id, createdAt: text, updatedAt: text, task: taskSchema, review: reviewSchema,
  versions: z.array(versionSchema).max(100),
  runs: z.array(evalRunSchema).max(50).optional().default([]),
}).strict();

export const workspaceSchema = z.object({ schemaVersion: z.literal(1), projects: z.array(projectSchema).max(100) }).strict();

export type Requirement = z.infer<typeof requirementSchema>;
export type Rule = z.infer<typeof ruleSchema>;
export type Task = z.infer<typeof taskSchema>;
export type Mark = z.infer<typeof markSchema>;
export type AutoMark = z.infer<typeof autoMarkSchema>;
export type FailureTag = z.infer<typeof failureTagSchema>;
export type RunArtifact = z.infer<typeof runArtifactSchema>;
export type EvalRun = z.infer<typeof evalRunSchema>;
export type Review = z.infer<typeof reviewSchema>;
export type Version = z.infer<typeof versionSchema>;
export type Project = z.infer<typeof projectSchema>;
export type Workspace = z.infer<typeof workspaceSchema>;
export type { TrajectoryStep };

export const uid = () => crypto.randomUUID();
export const emptyReview = (): Review => ({ reviewer: '', submission: '', notes: '', marks: {} });
export const emptyRun = (label = '新评测运行', modelId = 'candidate-model'): EvalRun => ({
  id: uid(),
  label,
  modelId,
  checkpoint: '',
  harnessVersion: 'game-eval-runner/2.0',
  source: 'human',
  reviewer: '',
  evaluatedAt: new Date().toISOString(),
  costUsd: 0,
  durationSec: 0,
  marks: {},
  autoMarks: {},
  failureTags: [],
  trajectory: [],
  artifacts: [],
  notes: '',
});

export const nextId = (prefix: string, items: { id: string }[]) => {
  const n = items.reduce((max, x) => {
    const value = x.id.startsWith(`${prefix}-`) ? Number(x.id.slice(prefix.length + 1)) : 0;
    return Number.isSafeInteger(value) && value >= 0 ? Math.max(max, value) : max;
  }, 0) + 1;
  return `${prefix}-${String(n).padStart(3, '0')}`;
};

export function newRequirement(task: Task, history: Requirement[] = []): Requirement {
  return { id: nextId('REQ', [...task.requirements, ...history, ...task.rules.flatMap(r => r.requirementIds.map(id => ({ id })))]), title: '', domain: task.domain, priority: 'P0', description: '', steps: '', acceptance: '' };
}

export function newRule(task: Task, history: Rule[] = []): Rule {
  return { id: nextId('RULE', [...task.rules, ...history]), title: '', requirementIds: [], dimension: '功能正确性', method: '专家试玩', weight: 0, gate: false, visibility: 'private', evidence: '', anchors: ['', '', '', '', ''] };
}
