<?php

declare(strict_types=1);

class OverridePhp84
{
    // @mago-expect analysis:invalid-attribute-target
    #[\Override]
    public int $value = 1;
}
