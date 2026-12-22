import type { RouteRecordRaw } from "vue-router";
import type { Component } from "vue";
import TerminalModule from "@/views/behavior/modules/TerminalModule.vue";
import LearningPolicyModule from "@/views/behavior/modules/LearningPolicyModule.vue";
import ModuleRecordsModule from "@/views/behavior/modules/ModuleRecordsModule.vue";

const MODULE_COMPONENTS: Partial<Record<BehaviorModuleId, Component>> = {
  terminal: TerminalModule,
  learning_policy: LearningPolicyModule,
};

/** 16 个零生产入口行为模块的 id（与 /api/v1/behavior/modules 一致）。 */
export const BEHAVIOR_MODULE_IDS = [
  "admission",
  "archive",
  "classify",
  "dns_security",
  "dpi",
  "feature_ops",
  "file_dlp",
  "learning_policy",
  "mail_protocol_audit",
  "performance",
  "shared_detection",
  "signature",
  "terminal",
  "third_party",
  "url_class",
  "value_added",
] as const;

export type BehaviorModuleId = (typeof BEHAVIOR_MODULE_IDS)[number];

/** 字面路径表：page gate 在 router 源码里按字面量匹配路由。 */
export const BEHAVIOR_MODULE_PATHS: Record<BehaviorModuleId, string> = {
  admission: "/behavior/module/admission",
  archive: "/behavior/module/archive",
  classify: "/behavior/module/classify",
  dns_security: "/behavior/module/dns_security",
  dpi: "/behavior/module/dpi",
  feature_ops: "/behavior/module/feature_ops",
  file_dlp: "/behavior/module/file_dlp",
  learning_policy: "/behavior/module/learning_policy",
  mail_protocol_audit: "/behavior/module/mail_protocol_audit",
  performance: "/behavior/module/performance",
  shared_detection: "/behavior/module/shared_detection",
  signature: "/behavior/module/signature",
  terminal: "/behavior/module/terminal",
  third_party: "/behavior/module/third_party",
  url_class: "/behavior/module/url_class",
  value_added: "/behavior/module/value_added",
};

export const behaviorModuleRoutes: RouteRecordRaw[] = BEHAVIOR_MODULE_IDS.map(
  (id) => ({
    path: BEHAVIOR_MODULE_PATHS[id],
    name: `routes.behavior-module-${id}`,
    component: MODULE_COMPONENTS[id] ?? ModuleRecordsModule,
    meta: { moduleId: id },
  }),
);

export const behaviorModuleNavChildren = BEHAVIOR_MODULE_IDS.map((id) => ({
  name: `routes.behavior-module-${id}`,
}));
