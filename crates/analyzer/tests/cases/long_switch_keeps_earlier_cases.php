<?php

declare(strict_types=1);

/** @param 'k50'|'k51' $key */
function last(string $key): int
{
    return $key === 'k50' ? 50 : 51;
}

/** @param 'k0'|'k1'|'k2'|'k3'|'k4'|'k5'|'k6'|'k7'|'k8'|'k9'|'k10'|'k11'|'k12'|'k13'|'k14'|'k15'|'k16'|'k17'|'k18'|'k19'|'k20'|'k21'|'k22'|'k23'|'k24'|'k25'|'k26'|'k27'|'k28'|'k29'|'k30'|'k31'|'k32'|'k33'|'k34'|'k35'|'k36'|'k37'|'k38'|'k39'|'k40'|'k41'|'k42'|'k43'|'k44'|'k45'|'k46'|'k47'|'k48'|'k49'|'k50'|'k51' $key */
function lookup(string $key): int
{
    switch ($key) {
        case 'k0':
            return 0;
        case 'k1':
            return 1;
        case 'k2':
            return 2;
        case 'k3':
            return 3;
        case 'k4':
            return 4;
        case 'k5':
            return 5;
        case 'k6':
            return 6;
        case 'k7':
            return 7;
        case 'k8':
            return 8;
        case 'k9':
            return 9;
        case 'k10':
            return 10;
        case 'k11':
            return 11;
        case 'k12':
            return 12;
        case 'k13':
            return 13;
        case 'k14':
            return 14;
        case 'k15':
            return 15;
        case 'k16':
            return 16;
        case 'k17':
            return 17;
        case 'k18':
            return 18;
        case 'k19':
            return 19;
        case 'k20':
            return 20;
        case 'k21':
            return 21;
        case 'k22':
            return 22;
        case 'k23':
            return 23;
        case 'k24':
            return 24;
        case 'k25':
            return 25;
        case 'k26':
            return 26;
        case 'k27':
            return 27;
        case 'k28':
            return 28;
        case 'k29':
            return 29;
        case 'k30':
            return 30;
        case 'k31':
            return 31;
        case 'k32':
            return 32;
        case 'k33':
            return 33;
        case 'k34':
            return 34;
        case 'k35':
            return 35;
        case 'k36':
            return 36;
        case 'k37':
            return 37;
        case 'k38':
            return 38;
        case 'k39':
            return 39;
        case 'k40':
            return 40;
        case 'k41':
            return 41;
        case 'k42':
            return 42;
        case 'k43':
            return 43;
        case 'k44':
            return 44;
        case 'k45':
            return 45;
        case 'k46':
            return 46;
        case 'k47':
            return 47;
        case 'k48':
            return 48;
        case 'k49':
            return 49;
        default:
            return last($key);
    }
}
