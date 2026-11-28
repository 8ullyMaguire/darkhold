import { render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import ShortlistTray from './ShortlistTray.svelte';

describe('ShortlistTray', () => {
  it('explains the signed-out empty state without touching localStorage', () => {
    const setItem = vi.spyOn(Storage.prototype, 'setItem');
    render(ShortlistTray, { props: { works: [], signedIn: false } });
    expect(
      screen.getByText(/Sign in to keep a shortlist\. Nothing is saved on this device\./),
    ).toBeTruthy();
    expect(setItem).not.toHaveBeenCalled();
    setItem.mockRestore();
  });
});
