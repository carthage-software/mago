<?php

declare(strict_types=1);

enum EnumCasesStatus
{
    case Active;
    case Inactive;
    case Pending;
}

/**
 * @param EnumCasesStatus::Active|EnumCasesStatus::Inactive|EnumCasesStatus::Pending $_status
 */
function enum_cases_take_all(EnumCasesStatus $_status): void
{
}

/**
 * @param list<EnumCasesStatus::Active|EnumCasesStatus::Inactive|EnumCasesStatus::Pending> $_statuses
 */
function enum_cases_take_list(array $_statuses): void
{
}

/**
 * @param EnumCasesStatus::Active|EnumCasesStatus::Inactive $_status
 */
function enum_cases_take_some(EnumCasesStatus $_status): void
{
}

/**
 * @param list<EnumCasesStatus> $statuses
 */
function enum_fits_union_of_its_cases(EnumCasesStatus $status, array $statuses): void
{
    enum_cases_take_all($status);
    enum_cases_take_list($statuses);

    // @mago-expect analysis:possibly-invalid-argument
    enum_cases_take_some($status);
}
