import type { Profile } from "../types";
import { api } from "../api/ipc";

// Store đơn giản cho danh sách profile (03-Technical-Architecture §11).
// Không lưu hàng nghìn plan item ở đây — chỉ metadata profile.

class ProfileStore {
  private profiles: Profile[] = [];
  private listeners: Array<() => void> = [];

  subscribe(fn: () => void) {
    this.listeners.push(fn);
  }

  private notify() {
    for (const fn of this.listeners) fn();
  }

  get all(): Profile[] {
    return this.profiles;
  }

  async load() {
    this.profiles = await api.profileList();
    this.notify();
  }

  async create(input: Omit<Profile, "id" | "enabled" | "created_at" | "updated_at" | "last_success_at">) {
    const p = await api.profileCreate(input as never);
    this.profiles = [p, ...this.profiles];
    this.notify();
    return p;
  }

  async remove(id: string) {
    await api.profileDelete(id);
    this.profiles = this.profiles.filter((p) => p.id !== id);
    this.notify();
  }
}

export const profileStore = new ProfileStore();
