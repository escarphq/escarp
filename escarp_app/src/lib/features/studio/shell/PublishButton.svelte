<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { PUBLISH_REASON } from '../session/studio-commands.ts';
	import { tooltip } from '../ui/tooltip.ts';
</script>

<button
	type="button"
	class="publish"
	aria-disabled="true"
	{@attach tooltip({ label: 'Publish', detail: PUBLISH_REASON })}
>
	Publish
</button>

<style>
	.publish {
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-5);
		border-radius: var(--studio-radius);
		background-color: color-mix(in oklch, var(--studio-accent) 45%, var(--studio-chrome));
		color: color-mix(in oklch, var(--studio-on-accent) 75%, transparent);
		font-weight: var(--font-weight-semibold);
	}
</style>
