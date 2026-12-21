<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';

	const session = getStudioSession();

	const command = session.commands.get('publish');
	const available = $derived(command?.isAvailable() ?? false);
	const reason = $derived(available ? undefined : command?.unavailableReason?.());
</script>

<button
	type="button"
	class={['publish', { available }]}
	aria-disabled={!available}
	aria-haspopup="dialog"
	{@attach tooltip(reason ? { label: m.studio_command_publish(), detail: reason } : undefined)}
	onclick={() => session.commands.run('publish')}
>
	{m.studio_command_publish()}
</button>

<style>
	.publish {
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-5);
		border-radius: var(--studio-radius);
		border: var(--border-width-thin) solid var(--studio-border-strong);
		background-color: var(--studio-raised);
		color: var(--studio-text-subtle);
		cursor: default;
		font-weight: var(--font-weight-semibold);
	}

	.publish.available {
		border-color: transparent;
		background-color: var(--studio-accent);
		color: var(--studio-on-accent);
	}

	.publish.available:hover {
		background-color: color-mix(in oklab, var(--studio-accent) 90%, var(--studio-text));
	}
</style>
