import {
  getAclL7Rules,
  addAclL7Rule,
  getAclL7Rule,
  delAclL7Rule,
  getProtocolTree,
  getAclL7Conflicts,
  getDecisionTable,
  applyDecisionTable,
  batchEnableAclL7Rules,
  batchDisableAclL7Rules,
  batchDeleteAclL7Rules,
  getReferenceCatalog,
  getAuditEvents,
  getAuditAgg,
  getAuditExport,
} from "@landscape-router/types/api/acl-l7-rules/acl-l7-rules";
import {
  listBehaviorModules,
  getBehaviorModuleOverview,
  getBehaviorModuleConfig,
  putBehaviorModuleConfig,
} from "@landscape-router/types/api/behavior-modules/behavior-modules";
import {
  listTerminals,
  terminalStats,
  listTerminalEvents,
  addTerminalEvent,
  patchTerminal,
  upsertTerminal,
} from "@landscape-router/types/api/behavior-terminal/behavior-terminal";
import {
  listLearnedFeatures,
  upsertLearnedFeature,
  deprecateLearnedFeature,
  learningPolicyStats,
} from "@landscape-router/types/api/behavior-learning-policy/behavior-learning-policy";
import {
  listModuleRecords,
  addModuleRecord,
  updateModuleRecord,
  deleteModuleRecord,
} from "@landscape-router/types/api/behavior-module-records/behavior-module-records";
import type {
  AclL7BatchResult,
  AclL7Conflict,
  AclL7Rule,
  BehaviorModuleConfig,
  BehaviorModuleListResponse,
  BehaviorModuleOverview,
  BehaviorReferenceCatalogResponse,
  BehaviorTerminal,
  BehaviorTerminalPatch,
  BehaviorTerminalStats,
  BehaviorTerminalEventPage,
  BehaviorTerminalPage,
  TerminalEvent,
  ListTerminalsParams,
  ListTerminalEventsParams,
  LearnedFeature,
  LearnedFeaturePage,
  LearnedFeatureStats,
  ListLearnedFeaturesParams,
  BehaviorModuleRecord,
  BehaviorModuleRecordPage,
  BehaviorModuleRecordInput,
  ListModuleRecordsParams,
  GetAclL7RulesParams,
  GetAuditAggParams,
  GetAuditEventsParams,
  GetAuditExportParams,
  GetProtocolTreeParams,
} from "@landscape-router/types/api/schemas";

export async function get_acl_l7_rules(params?: GetAclL7RulesParams) {
  return getAclL7Rules(params);
}

export async function get_acl_l7_rule(id: string): Promise<AclL7Rule> {
  return getAclL7Rule(id);
}

export async function push_acl_l7_rule(rule: AclL7Rule): Promise<AclL7Rule> {
  return addAclL7Rule(rule);
}

export async function delete_acl_l7_rule(id: string): Promise<void> {
  return delAclL7Rule(id);
}

export async function get_protocol_tree(params?: GetProtocolTreeParams) {
  return getProtocolTree(params);
}

export async function get_acl_l7_conflicts(): Promise<AclL7Conflict[]> {
  return getAclL7Conflicts();
}

export function get_decision_table() {
  return getDecisionTable();
}

export function apply_decision_table() {
  return applyDecisionTable();
}

export async function batch_enable_acl_l7_rules(
  ids: string[],
): Promise<AclL7BatchResult> {
  return batchEnableAclL7Rules({ ids });
}

export async function batch_disable_acl_l7_rules(
  ids: string[],
): Promise<AclL7BatchResult> {
  return batchDisableAclL7Rules({ ids });
}

export async function batch_delete_acl_l7_rules(
  ids: string[],
): Promise<AclL7BatchResult> {
  return batchDeleteAclL7Rules({ ids });
}

export async function get_reference_catalog(): Promise<BehaviorReferenceCatalogResponse> {
  return getReferenceCatalog();
}

export async function get_audit_events(params: GetAuditEventsParams) {
  return getAuditEvents(params);
}

export async function get_audit_agg(params: GetAuditAggParams) {
  return getAuditAgg(params);
}

export async function get_audit_export(params: GetAuditExportParams) {
  return getAuditExport(params);
}

export async function get_behavior_modules(): Promise<BehaviorModuleListResponse> {
  return listBehaviorModules();
}

export async function get_behavior_module_overview(
  module: string,
): Promise<BehaviorModuleOverview> {
  return getBehaviorModuleOverview(module);
}

export async function get_behavior_module_config(
  module: string,
): Promise<BehaviorModuleConfig> {
  return getBehaviorModuleConfig(module);
}

export async function put_behavior_module_config(
  module: string,
  config: string,
): Promise<BehaviorModuleConfig> {
  return putBehaviorModuleConfig(module, config);
}

export async function get_terminal_list(
  params?: ListTerminalsParams,
): Promise<BehaviorTerminalPage> {
  return listTerminals(params);
}

export async function get_terminal_stats(): Promise<BehaviorTerminalStats> {
  return terminalStats();
}

export async function get_terminal_events(
  params?: ListTerminalEventsParams,
): Promise<BehaviorTerminalEventPage> {
  return listTerminalEvents(params);
}

export async function add_terminal_event(
  event: TerminalEvent,
): Promise<TerminalEvent> {
  return addTerminalEvent(event);
}

export async function patch_terminal(
  mac: string,
  patch: BehaviorTerminalPatch,
): Promise<BehaviorTerminal> {
  return patchTerminal(mac, patch);
}

export async function upsert_terminal(
  terminal: BehaviorTerminal,
): Promise<BehaviorTerminal> {
  return upsertTerminal(terminal);
}

export async function get_learned_features(
  params?: ListLearnedFeaturesParams,
): Promise<LearnedFeaturePage> {
  return listLearnedFeatures(params);
}

export async function upsert_learned_feature(
  feature: LearnedFeature,
): Promise<LearnedFeature> {
  return upsertLearnedFeature(feature);
}

export async function deprecate_learned_feature(
  fingerprint: string,
): Promise<LearnedFeature> {
  return deprecateLearnedFeature(fingerprint);
}

export async function get_learning_policy_stats(): Promise<LearnedFeatureStats> {
  return learningPolicyStats();
}

export async function get_module_records(
  module: string,
  params?: ListModuleRecordsParams,
): Promise<BehaviorModuleRecordPage> {
  return listModuleRecords(module, params);
}

export async function add_module_record(
  module: string,
  input: BehaviorModuleRecordInput,
): Promise<BehaviorModuleRecord> {
  return addModuleRecord(module, input);
}

export async function update_module_record(
  module: string,
  id: string,
  input: BehaviorModuleRecordInput,
): Promise<BehaviorModuleRecord> {
  return updateModuleRecord(module, id, input);
}

export async function delete_module_record(
  module: string,
  id: string,
): Promise<boolean> {
  return deleteModuleRecord(module, id);
}
