<script setup lang="ts">
import { useI18n } from "vue-i18n";
import type {
  ScheduleWindow,
  Weekday,
} from "@landscape-router/types/api/schemas";
import { WEEKDAYS, hhmm_to_minute, minute_to_hhmm } from "@/lib/schedule";

const schedule = defineModel<ScheduleWindow[]>({ required: true });
const { t } = useI18n();

function add_window() {
  schedule.value = [
    ...(schedule.value ?? []),
    { days: ["mon"], start_minute: 480, end_minute: 1080 },
  ];
}

function remove_window(index: number) {
  schedule.value = (schedule.value ?? []).filter((_, i) => i !== index);
}

function set_days(index: number, value: Array<string | number>) {
  const days = value.map(String) as Weekday[];
  schedule.value = (schedule.value ?? []).map((window, i) =>
    i === index ? { ...window, days } : window,
  );
}

function set_time(
  index: number,
  key: "start_minute" | "end_minute",
  text: string,
) {
  const minute = hhmm_to_minute(text);
  if (minute === null) return;
  schedule.value = (schedule.value ?? []).map((window, i) =>
    i === index ? { ...window, [key]: minute } : window,
  );
}
</script>

<template>
  <n-flex vertical>
    <n-flex v-for="(window, index) in schedule" :key="index" align="center">
      <n-checkbox-group
        :value="window.days"
        @update:value="
          (value: Array<string | number>) => set_days(index, value)
        "
      >
        <n-checkbox v-for="day in WEEKDAYS" :key="day.value" :value="day.value">
          {{ day.label }}
        </n-checkbox>
      </n-checkbox-group>
      <n-input
        style="width: 86px"
        :value="minute_to_hhmm(window.start_minute)"
        placeholder="08:00"
        @update:value="
          (value: string) => set_time(index, 'start_minute', value)
        "
      />
      <span>-</span>
      <n-input
        style="width: 86px"
        :value="minute_to_hhmm(window.end_minute)"
        placeholder="18:00"
        @update:value="(value: string) => set_time(index, 'end_minute', value)"
      />
      <n-button size="small" @click="remove_window(index)">
        {{ t("behavior.acl_l7.schedule.remove") }}
      </n-button>
    </n-flex>
    <n-flex align="center">
      <n-button size="small" @click="add_window">
        {{ t("behavior.acl_l7.schedule.add") }}
      </n-button>
      <n-text depth="3">{{ t("behavior.acl_l7.schedule.always") }}</n-text>
    </n-flex>
  </n-flex>
</template>
