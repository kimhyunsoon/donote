// 열린 시트 수. 시트가 떠 있는 동안 뒤 화면은 눌리지 않는다
class Sheets {
  count = $state(0);
}

export const sheets = new Sheets();
