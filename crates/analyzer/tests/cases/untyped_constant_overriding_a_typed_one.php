<?php

declare(strict_types=1);

class UntypedConstantBase
{
    public const int D = 0;

    public const int E = 0;
}

interface UntypedConstantContract
{
    public const string NAME = 'a';
}

final class UntypedConstantChild extends UntypedConstantBase implements UntypedConstantContract
{
    public const D = 5;

    public const int E = 1;

    public const NAME = 'b';
}
