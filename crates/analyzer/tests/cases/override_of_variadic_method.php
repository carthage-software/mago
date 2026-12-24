<?php

declare(strict_types=1);

class OverrideOfVariadicParent
{
    public function values(int ...$values): void
    {
        echo count($values);
    }
}

class OverrideOfVariadicDropsIt extends OverrideOfVariadicParent
{
    // @mago-expect analysis:incompatible-parameter-count
    public function values(int $value = 0): void
    {
        echo $value;
    }
}

class OverrideOfVariadicChangesItsType extends OverrideOfVariadicParent
{
    // @mago-expect analysis:incompatible-parameter-type
    public function values(int $first = 0, string ...$rest): void
    {
        echo $first, count($rest);
    }
}

class OverrideOfVariadicKeepsIt extends OverrideOfVariadicParent
{
    public function values(int $values = 0, int|string ...$rest): void
    {
        echo $values, count($rest);
    }
}

class OverrideOfVariadicByReferenceParent
{
    public function values(int &...$values): void
    {
        echo count($values);
    }
}

class OverrideOfVariadicByReferenceChild extends OverrideOfVariadicByReferenceParent
{
    // @mago-expect analysis:incompatible-parameter-type
    public function values(int &$first = 0, int ...$rest): void
    {
        echo $first, count($rest);
    }
}
