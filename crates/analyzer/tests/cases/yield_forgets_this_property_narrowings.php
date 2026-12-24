<?php

declare(strict_types=1);

final class YieldSuspendedCache {
    public ?string $value = null;
    public readonly ?string $fixed;
    public function __construct() { $this->fixed = null; }

    /** @return Generator<int, int, mixed, string> */
    public function loadWithYield(): Generator {
        if ($this->value === null) { return ""; }
        yield 1;
        // @mago-expect analysis:nullable-return-statement,invalid-return-statement
        return $this->value;
    }

    /** @return Generator<int, int, mixed, string> */
    public function loadWithYieldFrom(): Generator {
        if ($this->value === null) { return ""; }
        yield from [1, 2];
        // @mago-expect analysis:nullable-return-statement,invalid-return-statement
        return $this->value;
    }

    /** @return Generator<int, int, mixed, string> */
    public function readonlyKept(): Generator {
        if ($this->fixed === null) { return ""; }
        yield 1;
        return $this->fixed;
    }
}
