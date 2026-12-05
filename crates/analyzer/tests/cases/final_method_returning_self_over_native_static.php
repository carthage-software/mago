<?php

declare(strict_types=1);

class Open
{
    /** @return self */
    // @mago-expect analysis:docblock-type-mismatch
    final public function finalMethod(): static
    {
        return $this;
    }

    /** @return self */
    // @mago-expect analysis:docblock-type-mismatch
    public function plainMethod(): static
    {
        return $this;
    }
}

final class Closed
{
    /** @return self */
    public function plainMethod(): static
    {
        return $this;
    }

    /** @return Closed */
    final public function finalMethod(): static
    {
        return $this;
    }
}
