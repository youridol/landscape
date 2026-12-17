import type { RouteRecordRaw } from "vue-router";
import BehaviorModuleView from "@/views/behavior/BehaviorModuleView.vue";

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

export const behaviorModuleRoutes: RouteRecordRaw[] = BEHAVIOR_MODULE_IDS.map(
  (id) => ({
    path: `/behavior/module/${id}`,
    name: `routes.behavior-module-${id}`,
    component: BehaviorModuleView,
    meta: { moduleId: id },
  }),
);

export const behaviorModuleNavChildren = BEHAVIOR_MODULE_IDS.map((id) => ({
  name: `routes.behavior-module-${id}`,
}));
