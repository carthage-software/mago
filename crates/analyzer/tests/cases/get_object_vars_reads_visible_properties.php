<?php

declare(strict_types=1);

final class GetObjectVarsDto
{
    public function __construct(
        private string $name,
        private int $age,
    ) {}

    /** @return array<array-key, mixed> */
    public function toArray(): array
    {
        return get_object_vars($this);
    }
}

final class GetObjectVarsHidden
{
    private string $secret = 'x';

    public string $shown = 'y';
}

/** @return array<array-key, mixed> */
function get_object_vars_from_outside(GetObjectVarsHidden $hidden): array
{
    return get_object_vars($hidden);
}

echo count((new GetObjectVarsDto('a', 1))->toArray());
