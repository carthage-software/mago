<?php

declare(strict_types=1);

class CloneOfThisCounter
{
    /** @return $this */
    public function copyAsThis(): static
    {
        return clone $this;
    }

    public function copyAsStatic(): static
    {
        return clone $this;
    }

    /** @return $this */
    public function self(): static
    {
        return $this;
    }
}
