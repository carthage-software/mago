<?php

declare(strict_types=1);

interface OverrideConstantsContract
{
    public const string NAME = 'contract';
}

class OverrideConstantsParent
{
    public const int LIMIT = 1;

    public int $value = 1;
}

final class OverrideConstantsChild extends OverrideConstantsParent implements OverrideConstantsContract
{
    #[\Override]
    public const int LIMIT = 2;

    #[\Override]
    public const string NAME = 'child';

    // @mago-expect analysis:invalid-override-attribute
    #[\Override]
    public const int OTHER = 3;

    #[\Override]
    public int $value = 2;
}

enum OverrideConstantsStatus: string
{
    // @mago-expect analysis:invalid-override-attribute
    #[\Override]
    case Active = 'active';
}
