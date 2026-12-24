<?php

declare(strict_types=1);

interface VirtualHookHasId
{
    public int $id { get; set; }
}

// @mago-expect analysis:unimplemented-abstract-property-hook
final class VirtualHookGetOnly implements VirtualHookHasId
{
    public int $id {
        get => 1;
    }
}

final class VirtualHookBackedGet implements VirtualHookHasId
{
    public int $id = 1 {
        get => $this->id * 2;
    }
}

abstract class VirtualHookAbstractHasId
{
    abstract public int $id { get; set; }
}

// @mago-expect analysis:unimplemented-abstract-property-hook
final class VirtualHookInheritsGetOnly extends VirtualHookAbstractHasId
{
    public int $id {
        get => 1;
    }
}

final class VirtualHookInheritsBackedGet extends VirtualHookAbstractHasId
{
    public int $id = 1 {
        get => $this->id;
    }
}
