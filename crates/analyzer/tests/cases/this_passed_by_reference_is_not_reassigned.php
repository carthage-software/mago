<?php

declare(strict_types=1);

function by_reference_replace(mixed &$value): void
{
    $value = new stdClass();
}

final class ThisPassedByReference
{
    public function name(): string
    {
        by_reference_replace($this);

        return $this->label();
    }

    public function label(): string
    {
        return 'self';
    }
}
