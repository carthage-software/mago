<?php

declare(strict_types=1);

abstract class ReadonlyAbstractGetParent
{
    abstract public string $value { get; }
}

final class ReadonlyAbstractGetChild extends ReadonlyAbstractGetParent
{
    public function __construct(
        public readonly string $value,
    ) {}
}

class ReadonlyVirtualGetParent
{
    public string $value {
        get => 'x';
    }
}

final class ReadonlyVirtualGetChild extends ReadonlyVirtualGetParent
{
    public function __construct(
        // @mago-expect analysis:incompatible-property-access,incompatible-readonly-modifier
        public readonly string $value,
    ) {}
}
