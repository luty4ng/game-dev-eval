import { describe, expect, it } from 'vitest';
import {
  agreementMetrics,
  compareRuns,
  comparisonMarkdown,
  failureBreakdown,
  parseWorkspace,
  runSummary,
  validateTask,
} from '../shared/domain';
import { analyzeTrajectory, cleanTrajectoryForSft, parseTrajectoryJsonl } from '../shared/trajectory';
import { defaultDatasetFilter, exportPostTrainingDataset } from '../shared/datasetExport';
import { gpuTerrainShowcaseProject, showcaseWorkspace } from '../shared/showcase';
import { emptyRun } from '../shared/model';

describe('M1: 多模型对比、Failure Mode 归因与向后兼容', () => {
  it('预装 Showcase 种子数据全部通过 validateTask 且三模型趋势与原报告一致', () => {
    const ws = showcaseWorkspace();
    expect(ws.projects.length).toBeGreaterThanOrEqual(3);
    for (const project of ws.projects) {
      expect(validateTask(project.task)).toEqual([]);
    }
    const raw = JSON.stringify(ws);
    expect(parseWorkspace(raw).projects.length).toBe(ws.projects.length);

    const terrain = gpuTerrainShowcaseProject();
    const cmp = compareRuns(terrain.task, terrain.runs);
    expect(cmp.rows.map(r => r.run.modelId)).toEqual(['gpt-5.6-sol', 'gpt-5.6-terra', 'gpt-5.6-luna']);
    expect(cmp.rows[0].summary.score).toBeGreaterThan(cmp.rows[1].summary.score);
    expect(cmp.rows[1].summary.score).toBeGreaterThan(cmp.rows[2].summary.score);
    expect(cmp.rows[0].rank).toBe(1);
    expect(cmp.rows[1].deltaFromBaseline).toBeLessThan(0);

    const md = comparisonMarkdown(terrain.task, terrain.runs);
    expect(md).toContain('模型横向对比矩阵');
    expect(md).toContain('Failure Mode 失败模式分布');
  });

  it('旧版无 runs 字段的 v1 工作区 JSON 可无损导入', () => {
    const terrain = gpuTerrainShowcaseProject();
    const legacyProject = { ...terrain } as Record<string, unknown>;
    delete legacyProject.runs;
    const parsed = parseWorkspace(JSON.stringify({ schemaVersion: 1, projects: [legacyProject] }));
    expect(parsed.projects[0].runs).toEqual([]);
  });

  it('Failure Mode 汇总与人机一致率指标计算准确', () => {
    const terrain = gpuTerrainShowcaseProject();
    const breakdown = failureBreakdown(terrain.runs);
    expect(breakdown.totalTags).toBe(6);
    expect(breakdown.items[0].count).toBeGreaterThanOrEqual(2);

    const sol = terrain.runs[0];
    const agree = agreementMetrics(terrain.task, sol);
    expect(agree.overlapCount).toBe(6);
    expect(agree.exactMatchPct).toBe(100);
    expect(agree.mae).toBe(0);

    const drifted = {
      ...sol,
      marks: { ...sol.marks, 'RULE-003': { score: 1, evidence: '人工复核下调' } },
    };
    const driftedAgree = agreementMetrics(terrain.task, drifted);
    expect(driftedAgree.exactMatchCount).toBe(5);
    expect(driftedAgree.withinOneCount).toBe(5);
    expect(driftedAgree.mae).toBeCloseTo(2 / 6, 2);
  });

  it('空 runs 与 Gate 失败覆写结论正确处理', () => {
    const terrain = gpuTerrainShowcaseProject();
    expect(compareRuns(terrain.task, []).rows).toEqual([]);

    const failGate = emptyRun('GateFail', 'm-fail');
    failGate.reviewer = '专家';
    failGate.marks = Object.fromEntries(terrain.task.rules.map(r => [r.id, { score: r.gate ? 1 : 4, evidence: '实测证据' }]));
    const summary = runSummary(terrain.task, failGate);
    expect(summary.gatePassed).toBe(false);
    expect(summary.verdict).toBe('不通过：硬门槛失败');
  });
});

describe('M2: Agent Trajectory 协议与过程指标', () => {
  it('区分正常轨迹、死循环轨迹与自修复轨迹指标', () => {
    const normal = analyzeTrajectory([
      { stepIndex: 0, phase: 'plan', thought: '规划', isError: false, tokens: 100, durationMs: 200 },
      { stepIndex: 1, phase: 'tool', thought: '写代码', toolName: 'write_file', toolArgs: '{}', toolOutput: 'ok', isError: false, tokens: 200, durationMs: 300 },
      { stepIndex: 2, phase: 'verify', thought: '验证', toolName: 'unity_play', toolArgs: '{}', toolOutput: 'pass', isError: false, tokens: 150, durationMs: 400 },
    ]);
    expect(normal.toolSuccessRate).toBe(100);
    expect(normal.loopRate).toBe(0);
    expect(normal.selfCorrectionRate).toBe(100);
    expect(normal.totalTokens).toBe(450);

    const loop = analyzeTrajectory([
      { stepIndex: 0, phase: 'tool', thought: '编译1', toolName: 'compile', toolArgs: '{}', toolOutput: 'CS0117', isError: true, errorSignature: 'CS0117' },
      { stepIndex: 1, phase: 'tool', thought: '编译2', toolName: 'compile', toolArgs: '{}', toolOutput: 'CS0117', isError: true, errorSignature: 'CS0117' },
      { stepIndex: 2, phase: 'tool', thought: '编译3', toolName: 'compile', toolArgs: '{}', toolOutput: 'CS0117', isError: true, errorSignature: 'CS0117' },
    ]);
    expect(loop.loopSteps).toBe(2);
    expect(loop.loopRate).toBeCloseTo(66.7, 1);
    expect(loop.selfCorrectionRate).toBe(0);

    const selfFixed = analyzeTrajectory([
      { stepIndex: 0, phase: 'tool', thought: '首次报错', toolName: 'verify', toolArgs: '{}', toolOutput: 'AABB_OVERLAP', isError: true, errorSignature: 'AABB' },
      { stepIndex: 1, phase: 'tool', thought: '修正坐标', toolName: 'move_prop', toolArgs: '{"x":5}', toolOutput: 'ok', isError: false },
      { stepIndex: 2, phase: 'verify', thought: '复检通过', toolName: 'verify', toolArgs: '{}', toolOutput: 'pass', isError: false },
    ]);
    expect(selfFixed.selfCorrections).toBe(1);
    expect(selfFixed.selfCorrectionRate).toBe(100);
  });

  it('parseTrajectoryJsonl 与 SFT 清洗折叠死循环并截断长输出', () => {
    const jsonl = [
      JSON.stringify({ stepIndex: 0, phase: 'tool', thought: 'err1', toolName: 'c', toolArgs: '{}', toolOutput: 'x'.repeat(200), isError: true, errorSignature: 'E1' }),
      JSON.stringify({ stepIndex: 1, phase: 'tool', thought: 'err2', toolName: 'c', toolArgs: '{}', toolOutput: 'dup', isError: true, errorSignature: 'E1' }),
      JSON.stringify({ stepIndex: 2, phase: 'final', thought: 'done', isError: false }),
    ].join('\n');
    const parsed = parseTrajectoryJsonl(jsonl);
    expect(parsed).toHaveLength(3);
    const { cleaned, droppedLoops, truncatedOutputs } = cleanTrajectoryForSft(parsed, { dropErrorLoops: true, maxOutputChars: 50 });
    expect(cleaned).toHaveLength(2);
    expect(droppedLoops).toBe(1);
    expect(truncatedOutputs).toBe(1);
  });
});

describe('M5: SFT / DPO / GRPO(RLVR) 清洗与导出', () => {
  it('DPO 正确按 Gate、分差过滤并输出清洗漏斗', () => {
    const ws = showcaseWorkspace();
    const res = exportPostTrainingDataset(ws.projects, 'dpo', {
      ...defaultDatasetFilter,
      minChosenScore: 75,
      minScoreGap: 8,
      requireChosenGate: true,
    });
    expect(res.records.length).toBeGreaterThanOrEqual(3);
    expect(res.funnel.afterDedup).toBe(res.records.length);
    for (const line of res.jsonl.trim().split('\n')) {
      const obj = JSON.parse(line);
      expect(obj).toHaveProperty('prompt');
      expect(obj).toHaveProperty('chosen');
      expect(obj).toHaveProperty('rejected');
      expect(obj.meta.score_gap).toBeGreaterThanOrEqual(8);
    }
  });

  it('SFT 输出标准 OpenAI messages 格式并清洗死循环，RLVR 输出二值门控与连续奖励权重', () => {
    const ws = showcaseWorkspace();
    const sft = exportPostTrainingDataset(ws.projects, 'sft', { ...defaultDatasetFilter, minChosenScore: 80 });
    expect(sft.records.length).toBeGreaterThanOrEqual(2);
    const firstSft = JSON.parse(sft.jsonl.trim().split('\n')[0]);
    expect(Array.isArray(firstSft.messages)).toBe(true);
    expect(firstSft.messages[0].role).toBe('system');

    const rlvr = exportPostTrainingDataset(ws.projects, 'rlvr', defaultDatasetFilter);
    expect(rlvr.records.length).toBe(ws.projects.length);
    const firstRlvr = JSON.parse(rlvr.jsonl.trim().split('\n')[0]);
    expect(firstRlvr.binary_gate_verifiers.length).toBeGreaterThanOrEqual(1);
    expect(firstRlvr.shaped_reward_rubric.weights.length).toBeGreaterThanOrEqual(1);
  });
});
