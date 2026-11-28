<?php

declare(strict_types=1);

class IntFloatOverrideParent
{
    public function takesInt(int $x): void {}

    public function givesFloat(): float
    {
        return 1.0;
    }

    public function takesNumber(int|float $x): void {}

    public function givesNumber(): int|float
    {
        return 1;
    }

    /** @param int $x */
    public function documented($x): void {}
}

final class IntFloatOverrideChild extends IntFloatOverrideParent
{
    public function takesInt(float $x): void {}

    public function givesFloat(): int
    {
        return 1;
    }

    public function takesNumber(int|float $x): void {}

    public function givesNumber(): float
    {
        return 1.0;
    }

    /** @param float $x */
    public function documented($x): void {}
}
