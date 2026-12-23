<?php

declare(strict_types=1);

class ThisNarrowedNode
{
    public function fluent(): static
    {
        return $this;
    }

    public function toChild(): static
    {
        if ($this instanceof ThisNarrowedChild) {
            return $this->fluent();
        }

        if ($this instanceof ThisNarrowedFinal) {
            return $this;
        }

        return $this;
    }
}

class ThisNarrowedChild extends ThisNarrowedNode {}

final class ThisNarrowedFinal extends ThisNarrowedNode {}
