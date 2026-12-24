<?php

declare(strict_types=1);

/**
 * @param array<array-key, mixed> $arguments
 */
function dispatch(string $hook, array $arguments): void
{
}

final class Query
{
    public bool $isFeed = false;

    public function run(): bool
    {
        dispatch('pre_query', array(&$this));

        $references = [&$this];
        $references[0] = null;

        return $this->isFeed;
    }
}
