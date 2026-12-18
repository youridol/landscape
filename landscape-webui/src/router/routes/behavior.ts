import type { RouteRecordRaw } from "vue-router";
import AclL7RuleList from "@/views/behavior/AclL7RuleList.vue";
import AclL7AuditList from "@/views/behavior/AclL7AuditList.vue";
import { behaviorModuleRoutes } from "../behavior_modules";

export const behaviorRoutes: RouteRecordRaw[] = [
  {
    path: "/behavior/acl-l7",
    name: "routes.acl-l7",
    component: AclL7RuleList,
  },
  {
    path: "/behavior/audit",
    name: "routes.behavior-audit",
    component: AclL7AuditList,
  },
  ...behaviorModuleRoutes,
];
