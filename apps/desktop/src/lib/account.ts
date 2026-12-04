import { invoke } from "@tauri-apps/api/core";
import type { PasswordRequirements } from "$lib/types/PasswordRequirements";

export const readPasswordRequirements = () =>
  invoke<PasswordRequirements>("read_password_requirements");

export const createAccount = (username: string, password: string) =>
  invoke<void>("create_account", { username, password });

// Resolves to true if the username and the password are valid.
export const login = (username: string, password: string) =>
  invoke<boolean>("login", { username, password });

// Returns the requirements that the password doesn't meet, with the same rules
// as the Rust code (src-tauri/src/backend/account.rs), which checks the
// password again when the account is created.
export function unmetPasswordRequirements(
  password: string,
  requirements: PasswordRequirements,
): string[] {
  const unmet: string[] = [];

  if ([...password].length < requirements.minLength) {
    unmet.push(`at least ${requirements.minLength} characters`);
  }
  if (requirements.requireUppercase && !/\p{Lu}/u.test(password)) {
    unmet.push("an uppercase letter");
  }
  if (requirements.requireLowercase && !/\p{Ll}/u.test(password)) {
    unmet.push("a lowercase letter");
  }
  if (requirements.requireDigit && !/[0-9]/.test(password)) {
    unmet.push("a number");
  }
  if (
    requirements.requireSpecialCharacter &&
    !/[^\p{L}\p{N}]/u.test(password)
  ) {
    unmet.push("a special character");
  }

  return unmet;
}
