<?php

declare(strict_types=1);

trait ProtectedTraitOverride
{
    protected function value(): int
    {
        return 2;
    }
}

class ProtectedTraitOverrideBase
{
    protected function value(): int
    {
        return 1;
    }

    /**
     * @param list<mixed> $_arguments
     */
    public function __call(string $name, array $_arguments): string
    {
        return $name;
    }

    public function read(ProtectedTraitOverrideChild $child): int
    {
        return $child->value();
    }
}

class ProtectedTraitOverrideChild extends ProtectedTraitOverrideBase
{
    use ProtectedTraitOverride;
}

class ProtectedTraitOverrideSibling extends ProtectedTraitOverrideBase
{
    public function readChild(ProtectedTraitOverrideChild $child): int
    {
        return $child->value();
    }
}
