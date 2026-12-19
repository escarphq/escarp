<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Avatar from '#lib/features/profiles/Avatar.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import AvatarPicker from './AvatarPicker.svelte';
	import type { DraftAvatar } from './profile-draft.ts';

	interface Props {
		username: string;
		displayName: string;
		avatar: DraftAvatar | null;
		error: string | null;
		onchange: () => void;
	}

	let { username, displayName, avatar = $bindable(), error, onchange }: Props = $props();

	const labelId = $props.id();
	const errorId = `${labelId}-error`;

	let picking = $state(false);
	let chooseButton = $state<HTMLDivElement>();

	export function focus() {
		chooseButton?.querySelector('button')?.focus();
	}

	function changeAvatar(next: DraftAvatar | null) {
		avatar = next;
		onchange();
	}

	function removeAvatar() {
		changeAvatar(null);
		focus();
	}
</script>

<div class="avatar-field" role="group" aria-labelledby={labelId}>
	<Avatar {username} {displayName} variants={avatar?.variants ?? []} size="profile" />
	<div class="content">
		<p id={labelId} class="label">{m.profile_avatar_label()}</p>
		<div class="actions">
			<div bind:this={chooseButton}>
				<Button
					onclick={() => (picking = true)}
					aria-haspopup="dialog"
					aria-describedby={error ? errorId : undefined}
				>
					{avatar ? m.profile_avatar_change() : m.profile_avatar_choose()}
				</Button>
			</div>
			{#if avatar}
				<Button variant="quiet" onclick={removeAvatar}>{m.profile_avatar_remove()}</Button>
			{/if}
		</div>
		{#if error}
			<p id={errorId} class="error">{error}</p>
		{/if}
		{#if avatar?.publishedUnder}
			<p class="note">{m.profile_avatar_publication({ license: avatar.publishedUnder })}</p>
		{:else if !avatar}
			<p class="note">{m.profile_avatar_generated()}</p>
		{/if}
	</div>
</div>

{#if picking}
	<AvatarPicker
		selectedId={avatar?.mediaId ?? null}
		onselect={changeAvatar}
		onclose={() => (picking = false)}
	/>
{/if}

<style>
	.avatar-field {
		display: flex;
		align-items: flex-start;
		gap: var(--space-5);
	}

	.content {
		display: grid;
		gap: var(--space-2);
		min-inline-size: 0;
	}

	.label {
		font-weight: var(--font-weight-medium);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.note,
	.error {
		font-size: var(--font-size-sm);
	}

	.note {
		color: var(--color-text-muted);
	}

	.error {
		color: var(--color-danger);
	}

	@media (width < 48rem) {
		.avatar-field {
			flex-direction: column;
			gap: var(--space-3);
		}
	}
</style>
