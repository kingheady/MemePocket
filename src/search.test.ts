import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { score } from "./search.ts";

describe("score 基础约定", () => {
  test("空白 query 返回 1", () => {
    assert.equal(score("", "猫咪.png"), 1);
    assert.equal(score("   ", "猫咪.png"), 1);
    assert.equal(score("\t\n\r ", "猫咪.png"), 1);
    assert.equal(score("　", "猫咪.png"), 1);
    assert.equal(score("", ""), 1);
  });

  test("空文本或无匹配返回 0", () => {
    assert.equal(score("猫咪", ""), 0);
    assert.equal(score("猫咪", "   \n\t"), 0);
    assert.equal(score("猫咪", "___---.png"), 0);
    assert.equal(score("不存在的检索词xyz", "猫咪_可爱.png"), 0);
    assert.equal(score("!!!", "猫咪_可爱.png"), 0);
  });

  test("返回值均为有限非负数字", () => {
    const samples = [
      score("", "a"),
      score("笑死", "笑死我了.png"),
      score("猫咪 可爱", "可爱猫咪.gif"),
      score("马", "马上来.png"),
      score("不存在的词", "完全无关的文本"),
    ];
    for (const s of samples) {
      assert.equal(typeof s, "number");
      assert.ok(Number.isFinite(s) && s >= 0);
    }
  });
});

describe("精确优先与口语/同义词分层", () => {
  test("精确全文 > 精确标签 > 前缀包含 > 中部包含 > 同义词 > 谐音模糊", () => {
    const sFull = score("笑死", "笑死.png");
    const sTag = score("笑死", "笑死_搞笑.png");
    const sPrefix = score("笑死", "笑死我了.png");
    const sMiddle = score("笑死", "哈哈笑死我了.png");
    const sSynonym = score("笑死", "笑不活了.png");
    const sFuzzy = score("笑死", "笑屎啦.png");

    assert.ok(sFull > sTag, `${sFull} should > ${sTag}`);
    assert.ok(sTag > sPrefix, `${sTag} should > ${sPrefix}`);
    assert.ok(sPrefix > sMiddle, `${sPrefix} should > ${sMiddle}`);
    assert.ok(sMiddle > sSynonym, `${sMiddle} should > ${sSynonym}`);
    assert.ok(sSynonym > sFuzzy, `${sSynonym} should > ${sFuzzy}`);
    assert.ok(sFuzzy > 0);
  });

  test("中文口语提示词可命中对应场景", () => {
    const colloquialCases: Array<[string, string]> = [
      ["笑不活了", "今天真的笑死我了.jpg"],
      ["我裂开了", "心态崩了.png"],
      ["家人们谁懂啊", "谁懂啊_无语住了.webp"],
      ["破防了", "呜呜呜_破大防.gif"],
      ["真的栓q", "谢谢老板_感恩的心.png"],
      ["早八哪有不疯的", "早八人_硬撑罢了.jpg"],
      ["摸鱼", "带薪摸鱼中.gif"],
      ["摆烂", "躺平了.jpg"],
      ["干饭人", "饿了_干饭魂.png"],
      ["绝绝子", "这也太强了吧_666.png"],
      ["芭比q了", "完了_完蛋了.jpg"],
      ["尊嘟假嘟", "真嘟假嘟.png"],
      ["精神状态良好", "查询精神状态_阴暗地爬行.png"],
    ];
    for (const [query, text] of colloquialCases) {
      assert.ok(score(query, text) > 0, `口语词「${query}」应命中「${text}」`);
    }
  });

  test("至少 30 组同义词场景库均可互相检索", () => {
    const synonymPairs: Array<[string, string]> = [
      ["笑死", "笑不活了"],
      ["搞笑", "沙雕"],
      ["开心", "美滋滋"],
      ["生气", "红温"],
      ["震惊", "瞳孔地震"],
      ["疑惑", "黑人问号"],
      ["害怕", "瑟瑟发抖"],
      ["害羞", "脸红"],
      ["委屈", "弱小可怜又无助"],
      ["无语", "流汗黄豆"],
      ["躺平", "摆烂"],
      ["爱你", "比心"],
      ["抱抱", "摸头杀"],
      ["可爱", "awsl"],
      ["早安", "早八人"],
      ["晚安", "goodnight"],
      ["谢谢", "栓q"],
      ["对不起", "斯密马赛"],
      ["好的", "收到"],
      ["不行", "达咩"],
      ["在吗", "稍等"],
      ["厉害", "yyds"],
      ["吃瓜", "前排围观"],
      ["上班", "打工人"],
      ["摸鱼", "带薪摸鱼"],
      ["干饭", "饿了"],
      ["没钱", "吃土"],
      ["发财", "一夜暴富"],
      ["周末", "周五"],
      ["猫咪", "哈基米"],
      ["狗狗", "修狗"],
      ["熊猫", "国宝"],
      ["考试", "逢考必过"],
      ["游戏", "开黑"],
      ["健身", "刘畊宏"],
      ["下雨", "暴雨"],
      ["堵车", "早高峰"],
      ["程序员", "写代码"],
      ["完了", "芭比q了"],
      ["绿茶", "阴阳怪气"],
      ["你好", "家人们"],
      ["拜拜", "溜了溜了"],
      ["单身", "柠檬精"],
      ["社恐", "i人"],
      ["画饼", "下次一定"],
      ["感冒", "多喝热水"],
      ["好看", "颜值"],
      ["我裂开了", "心态崩了"],
      ["偷笑", "坏笑"],
    ];
    assert.ok(synonymPairs.length >= 30);
    for (const [query, text] of synonymPairs) {
      assert.ok(score(query, text) > 0, `同义词「${query}」应命中「${text}」`);
    }
  });

  test("大小写、全角字符与文件扩展名归一化", () => {
    assert.ok(score("YYDS", "永远的神.jpg") > 0);
    assert.ok(score("yyds", "YYDS_绝绝子.GIF") > 0);
    assert.ok(score("６６６", "双击666.png") > 0);
    assert.ok(score("cat", "Cat_Meme.PNG") > 0);
    assert.ok(score("goodnight", "晚安啦.webp") > 0);
    assert.ok(score("bug", "debug日常.png") > 0);
  });
});

describe("文件名与标签双字模糊匹配", () => {
  test("常见分隔符、标签与扩展名可正确切分", () => {
    assert.ok(score("无语", "[无语]-流汗黄豆.webp") > 0);
    assert.ok(score("猫咪", "猫咪_可爱 (1).png") > 0);
    assert.ok(score("狗狗", "dog-meme_02.jpg") > 0);
    assert.ok(score("打工人", "#打工人# #摸鱼#") > 0);
  });

  test("长查询与短标签之间的双字重合匹配", () => {
    assert.ok(score("笑死我了", "笑死.gif") > 0);
    assert.ok(score("可爱猫咪", "小猫咪.jpg") > 0);
    assert.ok(score("搞笑猫咪", "猫咪_搞笑.png") > 0);
    assert.ok(score("今天真开心", "开心.png") > 0);
  });

  test("双字谐音/错别字与隔字按序模糊匹配", () => {
    const sHomophone = score("猫咪", "喵咪日常.jpg");
    const sOrderedGap = score("笑死", "笑到死.png");
    const sTypo = score("可爱", "可耐.jpg");
    assert.ok(sHomophone > 0);
    assert.ok(sOrderedGap > 0);
    assert.ok(sTypo > 0);
    // 字面精确命中应高于谐音/错别字模糊命中
    assert.ok(score("猫咪", "猫咪日常.jpg") > sHomophone);
  });
});

describe("多词查询与排序", () => {
  test("多词全命中 > 词序一致 > 覆盖率更高的候选", () => {
    const query = "可爱 猫咪";
    const candidates = [
      "搞笑图片.jpg",
      "可爱狗狗.jpg",
      "猫咪.jpg",
      "小猫咪的可爱日常.jpg",
      "可爱猫咪.png",
      "可爱_猫咪.gif",
    ];
    const ranked = [...candidates].sort(
      (a, b) => score(query, b) - score(query, a),
    );
    assert.equal(ranked[0], "可爱_猫咪.gif");
    assert.equal(ranked[1], "可爱猫咪.png");

    const sAll = score(query, "可爱_猫咪.gif");
    const sReverseOrder = score(query, "猫咪_可爱.gif");
    const sPartialExact = score(query, "猫咪.jpg");
    const sPartialPrefix = score(query, "可爱狗狗.jpg");
    const sNone = score(query, "搞笑图片.jpg");

    assert.ok(sAll > sReverseOrder, `${sAll} should > ${sReverseOrder}`);
    assert.ok(
      sReverseOrder > sPartialExact,
      `${sReverseOrder} should > ${sPartialExact}`,
    );
    assert.ok(
      sPartialExact > sPartialPrefix,
      `${sPartialExact} should > ${sPartialPrefix}`,
    );
    assert.ok(sPartialPrefix > 0);
    assert.equal(sNone, 0);
  });

  test("多词同义词与多词无空格查询也能合理打分", () => {
    assert.ok(score("搞笑 猫咪", "沙雕小猫.png") > 0);
    assert.ok(
      score("早安 打工人", "早八人_卑微打工人.jpg") >
        score("早安 打工人", "早安.png"),
    );
    assert.ok(score("摸鱼 干饭", "上班摸鱼_下班干饭.png") > 0);
  });
});

describe("避免常见单字误匹配", () => {
  test("高频虚词/泛化单字不触发误匹配", () => {
    const falsePositiveCases: Array<[string, string]> = [
      ["的", "我的猫咪.png"],
      ["了", "笑死我了.png"],
      ["我", "我裂开了.png"],
      ["你", "你好呀.png"],
      ["好", "你好_好看.png"],
      ["不", "不行_不要.png"],
      ["大", "大熊猫.png"],
      ["小", "小猫咪.png"],
      ["一", "一百个开心.png"],
      ["马", "马上来.png"],
      ["牛", "喝牛奶.png"],
      ["鸡", "去机场.png"],
      ["鸭", "吃烤鸭.png"],
      ["龙", "大龙虾.png"],
      ["猫", "熊猫头.png"],
      ["狗", "热狗.png"],
      ["车", "买车票.png"],
      ["火", "吃火锅.png"],
      ["水", "买水果.png"],
      ["6", "666.png"],
      ["1", "100分.png"],
      ["哈哈", "哈士奇.png"],
      ["你好", "我好.png"],
    ];
    for (const [query, text] of falsePositiveCases) {
      assert.equal(
        score(query, text),
        0,
        `单字/泛化词「${query}」不应误命中「${text}」`,
      );
    }
  });

  test("明确单字别名仍可检索对应多字标签，且完整单字标签优先", () => {
    assert.ok(score("猫", "猫咪.png") > 0);
    assert.ok(score("狗", "小狗狗.jpg") > 0);
    assert.ok(score("笑", "笑死我了.png") > 0);
    assert.ok(score("早", "早安.png") > 0);
    assert.ok(score("牛", "牛逼.png") > 0);
    assert.equal(score("猫", "熊猫.png"), 0);
    assert.equal(score("狗", "热狗.png"), 0);
    assert.ok(score("猫", "猫.png") > score("猫", "猫咪.png"));
    assert.ok(score("6", "6.png") > 0);
  });
});
