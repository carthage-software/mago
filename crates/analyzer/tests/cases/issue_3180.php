<?php

declare(strict_types=1);

trait Issue3180Runner
{
    public function run(): mixed
    {
        // @mago-expect analysis:non-existent-property,invalid-callable
        return ($this->callback)();
    }

    public function counter(): mixed
    {
        // @mago-expect analysis:non-existent-property
        return $this->counter;
    }
}

final class Issue3180Service
{
    use Issue3180Runner;
    use Issue3180Cache;

    private int $counter;

    private static int $hits = 0;

    /** @param Closure(): int $callback */
    public function __construct(
        private readonly Closure $callback,
        int $counter,
        // @mago-expect analysis:unused-property
        private readonly int $unused = 0,
    ) {
        $this->counter = $counter;
    }
}
