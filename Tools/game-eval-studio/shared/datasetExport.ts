import type { EvalRun, Project, Task } from './model';
import { agreementMetrics, runSummary } from './domain';
import { analyzeTrajectory, cleanTrajectoryForSft } from './trajectory';

export type DatasetFormat = 'dpo' | 'sft' | 'rlvr';

export type DatasetFilterOptions = {
  minChosenScore: number;
  minScoreGap: number;
  requireChosenGate: boolean;
  calibratedOnly: boolean;
  dropErrorLoops: boolean;
  maxOutputChars: number;
};

export const defaultDatasetFilter: DatasetFilterOptions = {
  minChosenScore: 75,
  minScoreGap: 8,
  requireChosenGate: true,
  calibratedOnly: false,
  dropErrorLoops: true,
  maxOutputChars: 1600,
};

export type CleaningFunnel = {
  totalCandidates: number;
  afterGate: number;
  afterQuality: number;
  afterDedup: number;
  droppedLoops: number;
  truncatedOutputs: number;
};

export type DatasetExportResult = {
  format: DatasetFormat;
  records: Record<string, unknown>[];
  jsonl: string;
  funnel: CleaningFunnel;
  dataCard: string;
};

function simpleHash(input: string): string {
  let h1 = 0xdeadbeef ^ input.length;
  let h2 = 0x41c6ce57 ^ input.length;
  for (let i = 0; i < input.length; i++) {
    const ch = input.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return `${(h2 >>> 0).toString(16).padStart(8, '0')}${(h1 >>> 0).toString(16).padStart(8, '0')}`;
}

function buildPublicPrompt(task: Task): string {
  const reqText = task.requirements
    .map(r => `- ${r.id} [${r.priority}] ${r.title}: ${r.description}\n  验收条件: ${r.acceptance}`)
    .join('\n');
  return [
    `# ${task.title}`,
    task.brief,
    `环境: ${task.engine} ${task.engineVersion} | ${task.platform} | 入口: ${task.scene} | Seed: ${task.seed}`,
    `约束: ${task.constraints}`,
    `## 需求列表\n${reqText}`,
    `## 交付物\n${task.deliverables}`,
  ].join('\n\n');
}

function formatRunResponse(task: Task, run: EvalRun, dropErrorLoops: boolean, maxOutputChars: number) {
  const { cleaned, droppedLoops, truncatedOutputs } = cleanTrajectoryForSft(run.trajectory, {
    dropErrorLoops,
    maxOutputChars,
  });
  if (cleaned.length > 0) {
    const body = cleaned
      .map(step => {
        const parts = [`[Step ${step.stepIndex} · ${step.phase}] ${step.thought}`];
        if (step.toolName) parts.push(`Tool: ${step.toolName}(${step.toolArgs ?? ''})`);
        if (step.toolOutput) parts.push(`Output${step.isError ? ' [ERROR]' : ''}: ${step.toolOutput}`);
        return parts.join('\n');
      })
      .join('\n\n');
    return { text: body, droppedLoops, truncatedOutputs };
  }
  const summaryLines = task.rules
    .map(r => {
      const mark = run.marks[r.id];
      return `- ${r.id} ${r.title}: ${mark?.score ?? 'N/A'}/4 · ${mark?.evidence || '无记录'}`;
    })
    .join('\n');
  return {
    text: `Model: ${run.modelId} (${run.label})\nNotes: ${run.notes || '无'}\nEvidence Summary:\n${summaryLines}`,
    droppedLoops: 0,
    truncatedOutputs: 0,
  };
}

function buildSftMessages(
  task: Task,
  run: EvalRun,
  options: DatasetFilterOptions,
): { messages: Record<string, unknown>[]; droppedLoops: number; truncatedOutputs: number } {
  const { cleaned, droppedLoops, truncatedOutputs } = cleanTrajectoryForSft(run.trajectory, {
    dropErrorLoops: options.dropErrorLoops,
    maxOutputChars: options.maxOutputChars,
  });

  const messages: Record<string, unknown>[] = [
    {
      role: 'system',
      content: `你是资深游戏开发与 ${task.engine} 引擎工程 Agent。请严格遵守任务环境、性能与验证约束，分步规划、调用工具并验证结果。`,
    },
    { role: 'user', content: buildPublicPrompt(task) },
  ];

  for (const step of cleaned) {
    if (step.toolName) {
      const callId = `call_${step.stepIndex}`;
      messages.push({
        role: 'assistant',
        content: step.thought,
        tool_calls: [
          {
            id: callId,
            type: 'function',
            function: { name: step.toolName, arguments: step.toolArgs ?? '{}' },
          },
        ],
      });
      messages.push({
        role: 'tool',
        tool_call_id: callId,
        name: step.toolName,
        content: step.toolOutput ?? '',
      });
    } else {
      messages.push({ role: 'assistant', content: step.thought });
    }
  }

  return { messages, droppedLoops, truncatedOutputs };
}

function isCalibrated(run: EvalRun): boolean {
  return Boolean(run.reviewer.trim()) && Object.values(run.marks).some(m => m.score != null && m.evidence.trim().length > 0);
}

export function exportPostTrainingDataset(
  projects: Project[],
  format: DatasetFormat,
  options: DatasetFilterOptions = defaultDatasetFilter,
): DatasetExportResult {
  const records: Record<string, unknown>[] = [];
  const seen = new Set<string>();
  const funnel: CleaningFunnel = {
    totalCandidates: 0,
    afterGate: 0,
    afterQuality: 0,
    afterDedup: 0,
    droppedLoops: 0,
    truncatedOutputs: 0,
  };

  if (format === 'dpo') {
    for (const project of projects) {
      const runs = project.runs ?? [];
      const evaluated = runs.map(run => ({ run, summary: runSummary(project.task, run), agree: agreementMetrics(project.task, run) }));
      const prompt = buildPublicPrompt(project.task);

      for (let i = 0; i < evaluated.length; i++) {
        for (let j = 0; j < evaluated.length; j++) {
          if (i === j) continue;
          const a = evaluated[i];
          const b = evaluated[j];
          if (a.summary.score <= b.summary.score) continue;
          funnel.totalCandidates += 1;

          if (options.requireChosenGate && !a.summary.gatePassed) continue;
          funnel.afterGate += 1;

          const gap = Math.round((a.summary.score - b.summary.score) * 100) / 100;
          if (a.summary.score < options.minChosenScore || gap < options.minScoreGap) continue;
          if (options.calibratedOnly && (!isCalibrated(a.run) || !isCalibrated(b.run))) continue;
          funnel.afterQuality += 1;

          const chosenFormatted = formatRunResponse(project.task, a.run, options.dropErrorLoops, options.maxOutputChars);
          const rejectedFormatted = formatRunResponse(project.task, b.run, options.dropErrorLoops, options.maxOutputChars);
          funnel.droppedLoops += chosenFormatted.droppedLoops + rejectedFormatted.droppedLoops;
          funnel.truncatedOutputs += chosenFormatted.truncatedOutputs + rejectedFormatted.truncatedOutputs;

          const contentHash = simpleHash(`${project.id}|${chosenFormatted.text}|${rejectedFormatted.text}`);
          if (seen.has(contentHash)) continue;
          seen.add(contentHash);
          funnel.afterDedup += 1;

          records.push({
            prompt,
            chosen: chosenFormatted.text,
            rejected: rejectedFormatted.text,
            meta: {
              task_id: project.id,
              task_title: project.task.title,
              domain: project.task.domain,
              chosen_model: a.run.modelId,
              rejected_model: b.run.modelId,
              chosen_score: a.summary.score,
              rejected_score: b.summary.score,
              score_gap: gap,
              chosen_gate_passed: a.summary.gatePassed,
              rejected_failure_modes: b.run.failureTags.map(t => t.modeId),
              content_hash: contentHash,
            },
          });
        }
      }
    }
  } else if (format === 'sft') {
    for (const project of projects) {
      for (const run of project.runs ?? []) {
        if (!run.trajectory.length) continue;
        funnel.totalCandidates += 1;
        const summary = runSummary(project.task, run);
        if (options.requireChosenGate && !summary.gatePassed) continue;
        funnel.afterGate += 1;

        if (summary.score < options.minChosenScore) continue;
        if (options.calibratedOnly && !isCalibrated(run)) continue;
        funnel.afterQuality += 1;

        const { messages, droppedLoops, truncatedOutputs } = buildSftMessages(project.task, run, options);
        funnel.droppedLoops += droppedLoops;
        funnel.truncatedOutputs += truncatedOutputs;

        const contentHash = simpleHash(`${project.id}|${JSON.stringify(messages)}`);
        if (seen.has(contentHash)) continue;
        seen.add(contentHash);
        funnel.afterDedup += 1;

        const trajMetrics = analyzeTrajectory(run.trajectory);
        records.push({
          messages,
          meta: {
            task_id: project.id,
            task_title: project.task.title,
            domain: project.task.domain,
            run_id: run.id,
            model_id: run.modelId,
            score: summary.score,
            gate_passed: summary.gatePassed,
            original_steps: trajMetrics.totalSteps,
            dropped_loop_steps: droppedLoops,
            tool_success_rate: trajMetrics.toolSuccessRate,
            content_hash: contentHash,
          },
        });
      }
    }
  } else {
    for (const project of projects) {
      const task = project.task;
      funnel.totalCandidates += 1;
      const gateRules = task.rules.filter(r => r.gate);
      if (options.requireChosenGate && !gateRules.length) continue;
      funnel.afterGate += 1;

      if (!task.requirements.length || !task.rules.length) continue;
      funnel.afterQuality += 1;

      const contentHash = simpleHash(`${task.id}|${JSON.stringify(task.rules)}`);
      if (seen.has(contentHash)) continue;
      seen.add(contentHash);
      funnel.afterDedup += 1;

      records.push({
        task_id: task.id,
        prompt: buildPublicPrompt(task),
        env_spec: {
          engine: task.engine,
          engine_version: task.engineVersion,
          platform: task.platform,
          baseline: task.baseline,
          scene: task.scene,
          seed: task.seed,
          hardware: task.hardware,
          time_budget_min: task.timeBudget,
        },
        binary_gate_verifiers: gateRules.map(r => ({
          rule_id: r.id,
          title: r.title,
          dimension: r.dimension,
          method: r.method,
          pass_min_score: 3,
          evidence: r.evidence,
        })),
        shaped_reward_rubric: {
          pass_threshold: task.passThreshold,
          weights: task.rules.map(r => ({
            rule_id: r.id,
            title: r.title,
            dimension: r.dimension,
            method: r.method,
            weight: r.weight,
            gate: r.gate,
            anchors: r.anchors,
          })),
        },
        meta: {
          domain: task.domain,
          difficulty: task.difficulty,
          content_hash: contentHash,
        },
      });
    }
  }

  const jsonl = records.map(r => JSON.stringify(r)).join('\n') + (records.length ? '\n' : '');
  const formatName = format === 'dpo' ? 'DPO Preference Pairs' : format === 'sft' ? 'SFT Multi-Turn Trajectories' : 'GRPO / RLVR Verifiable Tasks';
  const dataCard = [
    `# GameEval Studio Post-Training Data Card (${formatName})`,
    '',
    `- 导出格式：\`${format}.jsonl\`（兼容 LLaMA-Factory / TRL / verl）`,
    `- 覆盖任务数：${projects.length}`,
    `- 最终有效样本数：**${funnel.afterDedup}**`,
    '',
    '## 清洗漏斗统计',
    '',
    '| 阶段 | 数量 | 说明 |',
    '|---|---:|---|',
    `| 初始候选 | ${funnel.totalCandidates} | 原始任务 / 轨迹 / 运行对 |`,
    `| 硬门槛过滤后 | ${funnel.afterGate} | ${options.requireChosenGate ? '要求硬门槛（可运行性等）全部 ≥ 3 分' : '未启用硬门槛过滤'} |`,
    `| 质量/分差过滤后 | ${funnel.afterQuality} | 最低分 ≥ ${options.minChosenScore}${format === 'dpo' ? `，分差 ≥ ${options.minScoreGap}` : ''}${options.calibratedOnly ? '，仅限专家校准' : ''} |`,
    `| 去重后最终样本 | **${funnel.afterDedup}** | 按内容哈希去重（剔除死循环步 ${funnel.droppedLoops}，截断超长输出 ${funnel.truncatedOutputs}） |`,
    '',
    '## 过滤配置',
    '',
    '```json',
    JSON.stringify(options, null, 2),
    '```',
    '',
  ].join('\n');

  return { format, records, jsonl, funnel, dataCard };
}
