<?php

declare(strict_types=1);

class InstanceofUnionCat
{
    public function name(): string
    {
        return 'cat';
    }
}

final class InstanceofUnionDog
{
    public function name(): string
    {
        return 'dog';
    }
}

function instanceof_union_unexpected(InstanceofUnionCat|InstanceofUnionDog $pet, bool $expectCat): string
{
    $expected = $expectCat ? InstanceofUnionCat::class : InstanceofUnionDog::class;
    $unexpected = $pet instanceof $expected ? null : $pet;
    if ($unexpected !== null) {
        return $unexpected->name();
    }

    return 'ok';
}
