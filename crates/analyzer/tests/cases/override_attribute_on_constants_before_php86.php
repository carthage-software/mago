<?php

declare(strict_types=1);

class OverrideConstantsBeforePhp86Parent
{
    public const int LIMIT = 1;
}

final class OverrideConstantsBeforePhp86Child extends OverrideConstantsBeforePhp86Parent
{
    // @mago-expect analysis:invalid-attribute-target
    #[\Override]
    public const int LIMIT = 2;
}
