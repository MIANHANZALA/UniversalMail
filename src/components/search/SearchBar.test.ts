import { describe, expect, it, beforeEach } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import SearchBar from './SearchBar.svelte';
import { mailStore } from '$lib/stores/mailStore.svelte';

describe('SearchBar compact expandable behavior', () => {
  beforeEach(() => {
    mailStore.searchOpen = false;
    mailStore.searchQuery = '';
  });

  it('renders as an icon by default, expands and focuses on click, handles Enter/Escape and outside click', async () => {
    render(SearchBar);

    const openBtn = screen.getByRole('button', { name: 'Open search' });
    expect(screen.queryByRole('textbox', { name: 'Global email search' })).toBeNull();

    await fireEvent.click(openBtn);
    const input = screen.getByRole('textbox', { name: 'Global email search' }) as HTMLInputElement;
    expect(input).toBeTruthy();
    expect(document.activeElement).toBe(input);

    await fireEvent.input(input, { target: { value: 'is:unread elena' } });
    expect(mailStore.searchQuery).toBe('is:unread elena');

    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(mailStore.searchOpen).toBe(true);

    await fireEvent.keyDown(input, { key: 'Escape' });
    expect(mailStore.searchOpen).toBe(false);
    expect(screen.queryByRole('textbox', { name: 'Global email search' })).toBeNull();

    // Reopen and close via outside mousedown
    await fireEvent.click(screen.getByRole('button', { name: 'Open search' }));
    expect(screen.getByRole('textbox', { name: 'Global email search' })).toBeTruthy();
    await fireEvent.mouseDown(document.body);
    expect(mailStore.searchOpen).toBe(false);
  });
});
