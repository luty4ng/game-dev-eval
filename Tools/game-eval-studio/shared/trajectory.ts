import { z } from 'zod';

export const TRAJECTORY_PHASES = ['plan', 'tool', 'observe', 'verify', 'final'] as const;

const shortText = z.string().max(16000);
const smallText = z.string().max(500);

export const trajectoryStepSchema = z.object({
  stepIndex: z.number().int().min(0),
  phase: z.enum(TRAJECTORY_PHASES),
  thought: shortText,
  toolName: smallText.optional(),
  toolArgs: shortText.optional(),
  toolOutput: shortText.optional(),
  isError: z.boolean().default(false),
  errorSignature: smallText.optional(),
  tokens: z.number().int().nonnegative().optional(),
  durationMs: z.number().nonnegative().optional(),
  artifactRef: smallText.optional(),
}).strict();

export type TrajectoryStep = z.infer<typeof trajectoryStepSchema>;

export type TrajectoryMetrics = {
  totalSteps: number;
  toolCallCount: number;
  toolSuccessRate: number;
  errorCount: number;
  loopSteps: number;
  loopRate: number;
  selfCorrections: number;
  selfCorrectionRate: number;
  totalTokens: number;
  totalDurationMs: number;
};

const roundPct = (value: number) => Math.round(value * 1000) / 10;

export function analyzeTrajectory(steps: TrajectoryStep[]): TrajectoryMetrics {
  const ordered = [...steps].sort((a, b) => a.stepIndex - b.stepIndex);
  const totalSteps = ordered.length;
  const toolSteps = ordered.filter(s => Boolean(s.toolName && s.toolName.trim()));
  const toolCallCount = toolSteps.length;
  const toolSuccessCount = toolSteps.filter(s => !s.isError).length;
  const toolSuccessRate = toolCallCount > 0 ? roundPct(toolSuccessCount / toolCallCount) : 100;

  let errorCount = 0;
  let loopSteps = 0;
  let selfCorrections = 0;
  let totalTokens = 0;
  let totalDurationMs = 0;

  for (let i = 0; i < ordered.length; i++) {
    const step = ordered[i];
    totalTokens += step.tokens ?? 0;
    totalDurationMs += step.durationMs ?? 0;

    if (step.isError) {
      errorCount += 1;
      const recovered = ordered
        .slice(i + 1, i + 4)
        .some(next => !next.isError && (next.phase === 'tool' || next.phase === 'verify' || next.phase === 'observe' || next.phase === 'final'));
      if (recovered) selfCorrections += 1;
    }

    if (i > 0) {
      const prev = ordered[i - 1];
      const sameErrorSig = Boolean(step.isError && prev.isError && step.errorSignature && step.errorSignature === prev.errorSignature);
      const sameToolCall = Boolean(
        step.toolName
        && prev.toolName === step.toolName
        && (step.toolArgs ?? '') === (prev.toolArgs ?? ''),
      );
      if (sameErrorSig || sameToolCall) loopSteps += 1;
    }
  }

  const loopRate = totalSteps > 0 ? roundPct(loopSteps / totalSteps) : 0;
  const selfCorrectionRate = errorCount > 0 ? roundPct(selfCorrections / errorCount) : 100;

  return {
    totalSteps,
    toolCallCount,
    toolSuccessRate,
    errorCount,
    loopSteps,
    loopRate,
    selfCorrections,
    selfCorrectionRate,
    totalTokens,
    totalDurationMs: Math.round(totalDurationMs),
  };
}

export function parseTrajectoryJsonl(raw: string): TrajectoryStep[] {
  const lines = raw
    .split(/\r?\n/)
    .map(line => line.trim())
    .filter(Boolean);
  if (!lines.length) throw new Error('轨迹文件为空，请提供有效的 trajectory.jsonl。');
  if (lines.length > 500) throw new Error('单条运行轨迹最多支持 500 个步骤。');
  return lines.map((line, idx) => {
    let parsed: unknown;
    try { parsed = JSON.parse(line); }
    catch { throw new Error(`第 ${idx + 1} 行不是有效的 JSON。`); }
    const result = trajectoryStepSchema.safeParse(parsed);
    if (!result.success) {
      throw new Error(`第 ${idx + 1} 行轨迹字段不合法：${result.error.issues[0]?.path.join('.') || 'step'}`);
    }
    return result.data;
  });
}

export function cleanTrajectoryForSft(
  steps: TrajectoryStep[],
  options: { dropErrorLoops?: boolean; maxOutputChars?: number } = {},
): { cleaned: TrajectoryStep[]; droppedLoops: number; truncatedOutputs: number } {
  const dropErrorLoops = options.dropErrorLoops ?? true;
  const maxOutputChars = options.maxOutputChars ?? 1600;
  const ordered = [...steps].sort((a, b) => a.stepIndex - b.stepIndex);
  const cleaned: TrajectoryStep[] = [];
  let droppedLoops = 0;
  let truncatedOutputs = 0;

  for (let i = 0; i < ordered.length; i++) {
    const step = ordered[i];
    if (dropErrorLoops && i > 0) {
      const prev = ordered[i - 1];
      const dupError = Boolean(step.isError && prev.isError && step.errorSignature && step.errorSignature === prev.errorSignature);
      const dupCall = Boolean(step.isError && step.toolName && step.toolName === prev.toolName && (step.toolArgs ?? '') === (prev.toolArgs ?? ''));
      if (dupError || dupCall) {
        droppedLoops += 1;
        continue;
      }
    }
    let toolOutput = step.toolOutput;
    if (toolOutput && toolOutput.length > maxOutputChars) {
      toolOutput = `${toolOutput.slice(0, maxOutputChars)}\n...[truncated ${toolOutput.length - maxOutputChars} chars]`;
      truncatedOutputs += 1;
    }
    cleaned.push({ ...step, toolOutput });
  }
  return { cleaned, droppedLoops, truncatedOutputs };
}
