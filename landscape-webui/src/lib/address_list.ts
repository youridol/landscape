export function split_address_tokens(text: string): string[] {
  return text
    .split(/[\s,;，；]+/)
    .map((item) => item.trim())
    .filter((item) => item.length > 0);
}

export function is_ipv4(token: string): boolean {
  const parts = token.split(".");
  if (parts.length !== 4) return false;
  return parts.every((part) => /^\d{1,3}$/.test(part) && Number(part) <= 255);
}

export function is_ipv4_cidr(token: string): boolean {
  const [addr, prefix, ...rest] = token.split("/");
  if (rest.length > 0 || prefix === undefined) return false;
  if (!/^\d{1,2}$/.test(prefix) || Number(prefix) > 32) return false;
  return is_ipv4(addr);
}

export function is_ipv6(token: string): boolean {
  return (
    token.includes(":") &&
    /^[0-9a-fA-F:]+$/.test(token) &&
    token.split(":").length <= 9
  );
}

export function is_ipv6_cidr(token: string): boolean {
  const [addr, prefix, ...rest] = token.split("/");
  if (rest.length > 0 || prefix === undefined) return false;
  if (!/^\d{1,3}$/.test(prefix) || Number(prefix) > 128) return false;
  return is_ipv6(addr);
}

export function is_mac(token: string): boolean {
  return (
    /^([0-9a-fA-F]{2}[:-]){5}[0-9a-fA-F]{2}$/.test(token) ||
    /^([0-9a-fA-F]{4}\.){2}[0-9a-fA-F]{4}$/.test(token)
  );
}

export function is_address_group(token: string): boolean {
  return /^(address|ipmac|sstap):./.test(token);
}

export function is_valid_address_token(token: string): boolean {
  return (
    is_ipv4(token) ||
    is_ipv4_cidr(token) ||
    is_ipv6(token) ||
    is_ipv6_cidr(token) ||
    is_mac(token) ||
    is_address_group(token)
  );
}

export function add_address_token(text: string, token: string): string {
  const trimmed = token.trim();
  if (!trimmed) return text;
  const items = split_address_tokens(text);
  if (items.includes(trimmed)) return items.join("\n");
  return [...items, trimmed].join("\n");
}

export function remove_address_token(text: string, token: string): string {
  return split_address_tokens(text)
    .filter((item) => item !== token)
    .join("\n");
}

export function merge_address_text(current: string, pasted: string): string {
  const items = split_address_tokens(current);
  for (const token of split_address_tokens(pasted)) {
    if (!items.includes(token)) items.push(token);
  }
  return items.join("\n");
}

export function invalid_address_tokens(pasted: string): string[] {
  return split_address_tokens(pasted).filter(
    (token) => !is_valid_address_token(token),
  );
}
