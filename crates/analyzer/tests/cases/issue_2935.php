<?php

declare(strict_types=1);

interface Issue2935Named
{
    public function label(): string;
}

abstract class Issue2935Base
{
    public function name(): string
    {
        return 'base';
    }
}

trait Issue2935Trait
{
    public function viaAssert(): string
    {
        assert($this instanceof Issue2935Base);

        // @mago-expect analysis:non-existent-method
        $this->doesNotExist();

        return $this->name();
    }

    public function viaCondition(): string
    {
        if ($this instanceof Issue2935Base) {
            return $this->name();
        }

        return '';
    }

    public function viaInterface(): string
    {
        if ($this instanceof Issue2935Named) {
            return $this->label();
        }

        return '';
    }

    public function viaFinalUser(): string
    {
        if ($this instanceof Issue2935Concrete) {
            return $this->label();
        }

        return '';
    }

    public function viaUnrelatedFinal(): string
    {
        // @mago-expect analysis:impossible-condition
        if ($this instanceof Issue2935Unrelated) {
            return 'unrelated';
        }

        return '';
    }

    public function same(Issue2935Base $other): bool
    {
        return $this === $other;
    }
}

final class Issue2935Concrete extends Issue2935Base implements Issue2935Named
{
    use Issue2935Trait;

    public function label(): string
    {
        return 'concrete';
    }
}

final class Issue2935Unrelated
{
}
