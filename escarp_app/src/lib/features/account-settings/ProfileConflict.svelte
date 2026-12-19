<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { OwnProfile } from './api.ts';
	import type { ProfileField } from './profile-draft.ts';

	interface Props {
		conflicts: readonly ProfileField[];
		current: OwnProfile;
		ondiscard: () => void;
	}

	let { conflicts, current, ondiscard }: Props = $props();

	function describeConflict(field: ProfileField): string {
		switch (field) {
			case 'displayName':
				return m.profile_conflict_display_name({ name: current.displayName });
			case 'biography':
				return m.profile_conflict_biography();
			case 'avatar':
				return m.profile_conflict_avatar();
		}
	}
</script>

<div class="conflict">
	<div role="alert">
		<Notice tone="danger" title={m.profile_conflict_title()}>
			<p>{m.profile_conflict_message()}</p>
			{#if conflicts.length > 0}
				<ul>
					{#each conflicts as field (field)}
						<li>{describeConflict(field)}</li>
					{/each}
				</ul>
			{/if}
		</Notice>
	</div>
	<div>
		<Button onclick={ondiscard}>{m.profile_conflict_discard()}</Button>
	</div>
</div>

<style>
	.conflict {
		display: grid;
		gap: var(--space-3);
	}

	ul {
		margin: var(--space-2) 0 0;
		padding-inline-start: var(--space-5);
		overflow-wrap: anywhere;
	}
</style>
