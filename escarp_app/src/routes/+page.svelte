<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<svelte:head>
	<title>Escarp</title>
	<meta name="description" content="Escarp is an independent, open-source encyclopedia." />
</svelte:head>

<main>
	<h1>Escarp</h1>
	<p>An independent, open-source encyclopedia. Escarp is in early development.</p>
</main>

<style>
	main {
		display: grid;
		gap: var(--space-4);
		max-width: var(--measure-reading);
		margin-inline: auto;
		padding: var(--space-9) var(--space-5);
	}

	h1 {
		font-family: var(--font-family-serif);
		font-size: var(--font-size-4xl);
		font-weight: var(--font-weight-semibold);
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-lg);
		line-height: var(--line-height-reading);
	}
</style>
