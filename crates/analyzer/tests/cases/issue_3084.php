<?php

declare(strict_types=1);

final class Issue3084Base
{
    public const int BASE = 32;
}

final class Issue3084Limits
{
    public const int BASE = 32;
    public const int PRODUCT = self::BASE * 4;
    public const int SUM = self::BASE + 1;
    public const UNTYPED_PRODUCT = self::BASE * 4;
    public const int FOREIGN_PRODUCT = Issue3084Base::BASE * 4;
    public const ?int NULLABLE_PRODUCT = Issue3084Base::BASE * 4;
}

final class Issue3084Alias
{
    public const ALIAS = Issue3084Limits::FOREIGN_PRODUCT;
}

function issue_3084_takes_int(int $_value): void {}

function issue_3084(): void
{
    issue_3084_takes_int(Issue3084Limits::PRODUCT);
    issue_3084_takes_int(Issue3084Limits::SUM);
    issue_3084_takes_int(Issue3084Limits::UNTYPED_PRODUCT);
    issue_3084_takes_int(Issue3084Limits::FOREIGN_PRODUCT);
    issue_3084_takes_int(Issue3084Limits::NULLABLE_PRODUCT);
    issue_3084_takes_int(Issue3084Alias::ALIAS);
}
